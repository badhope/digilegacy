//! Local GGUF model catalog, resumable download and runtime activation.
//!
//! The catalog is intentionally small and curated: the default is
//! MiniCPM5-1B (1.08B, 128K context, standard Llama architecture), plus one
//! quality option that is clearly labelled as actually >2B.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const DEFAULT_PORT: u16 = 11435;
const MAX_PORT_TRIES: u16 = 5;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub params: &'static str,
    pub context: u64,
    pub size_bytes: u64,
    pub sha256: &'static str,
    pub license: &'static str,
    pub description: &'static str,
    pub runtime: &'static str,
    pub file_name: &'static str,
    pub download_url: &'static str,
    pub model_id: &'static str,
}

pub const CATALOG: &[ModelSpec] = &[
    ModelSpec {
        id: "minicpm5-1b",
        name: "MiniCPM5-1B",
        params: "1.08B 稠密",
        context: 131_072,
        size_bytes: 688_065_920,
        sha256: "81b64d05a23b17b34c475f42b3e72fbde62d4b92cc34541f7a8031d0752deafa",
        license: "Apache-2.0",
        description: "轻量测试候选：1.08B 稠密参数，128K 上下文，标准 Llama 架构，适合基础规划与日常生成测试。",
        runtime: "llama.cpp",
        file_name: "MiniCPM5-1B-Q4_K_M.gguf",
        download_url: "https://modelscope.cn/models/OpenBMB/MiniCPM5-1B-GGUF/resolve/master/MiniCPM5-1B-Q4_K_M.gguf",
        model_id: "MiniCPM5-1B-Q4_K_M",
    },
    ModelSpec {
        id: "minicpm5-2b",
        name: "MiniCPM5-2B",
        params: "2.52B 稠密",
        context: 131_072,
        size_bytes: 1_561_318_368,
        sha256: "ec2d5801640099e97d8d7e8003ad4d81f336e757811f03a26173dddf386602fd",
        license: "Apache-2.0",
        description: "较大测试候选：2.52B 稠密参数，128K 上下文，适合长文本与工具调用测试。",
        runtime: "llama.cpp",
        file_name: "MiniCPM5-2B-Q4_K_M.gguf",
        download_url: "https://modelscope.cn/models/OpenBMB/MiniCPM5-2B-GGUF/resolve/master/MiniCPM5-2B-Q4_K_M.gguf",
        model_id: "MiniCPM5-2B-Q4_K_M",
    },
];

/// A local-model failure that carries the platform error code the HTTP layer
/// should return. Keeping the mapping here avoids turning every failure into a
/// 502 provider error.
#[derive(Debug, Clone)]
pub struct LocalModelError {
    pub code: &'static str,
    pub message: String,
}

impl LocalModelError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadState {
    status: String,
    downloaded: u64,
    total: u64,
    error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ActiveConfig {
    id: String,
    model: String,
    base_url: String,
    api_key: String,
    path: String,
    #[serde(default)]
    pid: Option<u32>,
}

fn active_port(config: &ActiveConfig) -> Option<u16> {
    url::Url::parse(config.base_url.trim())
        .ok()
        .and_then(|url| url.port())
}

fn terminate_pid(pid: u32) {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let Ok(mut system) = System::new() else {
        return;
    };
    let target = Pid::from_u32(pid);
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[target]),
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    if let Some(process) = system.process(target) {
        let is_sidecar = process
            .cmd()
            .iter()
            .any(|arg| arg.to_string_lossy().contains("local_model_server.py"));
        if is_sidecar {
            let _ = process.kill();
        }
    }
}

fn sidecar_process(pid: u32) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let Ok(mut system) = System::new() else {
        return false;
    };
    let target = Pid::from_u32(pid);
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[target]),
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    system.process(target).is_some_and(|process| {
        process
            .cmd()
            .iter()
            .any(|arg| arg.to_string_lossy().contains("local_model_server.py"))
    })
}

fn runtime_context() -> u32 {
    std::env::var("DIGILEGACY_LOCAL_MODEL_CTX")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|value| (2048..=131_072).contains(value))
        .unwrap_or(8192)
}

struct RuntimeHandle {
    child: Child,
    port: u16,
    id: String,
}

fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("读取模型文件失败: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| format!("读取模型文件失败: {e}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(data_encoding::HEXLOWER.encode(&hasher.finalize()))
}

pub struct Manager {
    root: PathBuf,
    downloads: Mutex<HashMap<String, DownloadState>>,
    runtime: Mutex<Option<RuntimeHandle>>,
    activation: Mutex<()>,
}

impl Manager {
    fn new(root: PathBuf) -> Self {
        let _ = fs::create_dir_all(&root);
        Self {
            root,
            downloads: Mutex::new(HashMap::new()),
            runtime: Mutex::new(None),
            activation: Mutex::new(()),
        }
    }

    pub fn global() -> &'static Self {
        static MANAGER: OnceLock<Manager> = OnceLock::new();
        MANAGER.get_or_init(|| {
            let root = std::env::var("DIGILEGACY_MODELS_DIR")
                .ok()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("data/models"));
            let manager = Manager::new(root);
            manager.discard_stale_active();
            manager
        })
    }

    fn model_dir(&self, spec: &ModelSpec) -> PathBuf {
        self.root.join(spec.id)
    }

    fn model_path(&self, spec: &ModelSpec) -> PathBuf {
        self.model_dir(spec).join(spec.file_name)
    }

    fn marker_path(&self, spec: &ModelSpec) -> PathBuf {
        self.model_path(spec).with_extension("gguf.sha256")
    }

    fn active_path(&self) -> PathBuf {
        self.root.join("active.json")
    }

    fn read_active(&self) -> Option<ActiveConfig> {
        let text = fs::read_to_string(self.active_path()).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn discard_stale_active(&self) {
        let path = self.active_path();
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => return,
        };
        let active: ActiveConfig = match serde_json::from_str(&text) {
            Ok(active) => active,
            Err(_) => {
                let _ = fs::remove_file(&path);
                return;
            }
        };
        if !CATALOG.iter().any(|spec| spec.id == active.id) {
            if let Some(pid) = active.pid {
                terminate_pid(pid);
            }
            let _ = fs::remove_file(self.active_path());
            return;
        }
        let process_alive = active.pid.map(sidecar_process).unwrap_or(false);
        if process_alive || self.probe_active(&active).is_some() {
            return;
        }
        let _ = fs::remove_file(self.active_path());
    }

    fn is_verified(&self, spec: &ModelSpec) -> bool {
        let marker = self.marker_path(spec);
        let model = self.model_path(spec);
        if !marker.exists() || !model.exists() {
            return false;
        }
        let size_matches = fs::metadata(&model)
            .map(|metadata| metadata.len() == spec.size_bytes)
            .unwrap_or(false);
        size_matches
            && fs::read_to_string(marker)
                .map(|value| value.trim() == spec.sha256)
                .unwrap_or(false)
    }

    pub fn status(&self) -> serde_json::Value {
        let active = self.read_active();
        let runtime = self.runtime.lock().ok().and_then(|mut guard| {
            guard
                .as_mut()
                .and_then(|handle| match handle.child.try_wait() {
                    Ok(None) => Some((handle.id.clone(), handle.port)),
                    _ => None,
                })
        });
        let runtime =
            runtime.or_else(|| active.as_ref().and_then(|value| self.probe_active(value)));
        let downloads = self.downloads.lock().ok();
        let items: Vec<serde_json::Value> = CATALOG
            .iter()
            .map(|spec| {
                let path = self.model_path(spec);
                let verified = self.is_verified(spec);
                let in_flight = downloads
                    .as_ref()
                    .and_then(|map| map.get(spec.id))
                    .cloned()
                    .unwrap_or_default();
                let downloaded_bytes = if in_flight.status == "downloading" {
                    in_flight.downloaded
                } else {
                    let part = path.with_extension("gguf.part");
                    fs::metadata(&path)
                        .or_else(|_| fs::metadata(&part))
                        .map(|m| m.len())
                        .unwrap_or(0)
                };
                let status = if verified {
                    "ready".to_string()
                } else if in_flight.status == "downloading" {
                    "downloading".to_string()
                } else if in_flight.status == "failed" {
                    "failed".to_string()
                } else if downloaded_bytes > 0 {
                    "partial".to_string()
                } else {
                    "missing".to_string()
                };
                let progress = if status == "ready" {
                    1.0
                } else if in_flight.total > 0 {
                    (in_flight.downloaded as f64 / in_flight.total as f64).min(1.0)
                } else if spec.size_bytes > 0 {
                    (downloaded_bytes as f64 / spec.size_bytes as f64).min(1.0)
                } else {
                    0.0
                };
                let active_here = active
                    .as_ref()
                    .map(|value| value.id == spec.id)
                    .unwrap_or(false)
                    && runtime
                        .as_ref()
                        .map(|(id, _)| id == spec.id)
                        .unwrap_or(false);
                serde_json::json!({
                    "id": spec.id,
                    "name": spec.name,
                    "params": spec.params,
                    "context": spec.context,
                    "sizeBytes": spec.size_bytes,
                    "sha256": spec.sha256,
                    "license": spec.license,
                    "description": spec.description,
                    "runtime": spec.runtime,
                    "fileName": spec.file_name,
                    "downloadUrl": spec.download_url,
                    "modelId": spec.model_id,
                    "downloadedBytes": downloaded_bytes,
                    "verified": verified,
                    "status": status,
                    "progress": progress,
                    "error": in_flight.error,
                    "active": active_here,
                })
            })
            .collect();
        serde_json::json!({
            "items": items,
            "root": self.root,
            "active": active,
            "runtime": runtime.map(|(id, port)| serde_json::json!({
                "running": true,
                "id": id,
                "port": port,
                "baseUrl": format!("http://127.0.0.1:{port}/v1"),
            })).unwrap_or_else(|| serde_json::json!({"running": false})),
        })
    }

    pub fn start_download(&self, id: &str) -> Result<serde_json::Value, LocalModelError> {
        let spec = CATALOG
            .iter()
            .find(|spec| spec.id == id)
            .ok_or_else(|| LocalModelError::new("NOT_FOUND", format!("未知本地模型: {id}")))?;
        if self.is_verified(spec) {
            return Ok(serde_json::json!({"id": id, "status": "ready"}));
        }
        let mut downloads = self
            .downloads
            .lock()
            .map_err(|_| LocalModelError::new("INTERNAL", "下载状态锁失败"))?;
        if downloads
            .get(id)
            .map(|state| state.status == "downloading")
            .unwrap_or(false)
        {
            return Ok(serde_json::json!({"id": id, "status": "downloading"}));
        }
        downloads.insert(
            id.to_string(),
            DownloadState {
                status: "downloading".to_string(),
                downloaded: 0,
                total: spec.size_bytes,
                error: None,
            },
        );
        drop(downloads);

        let response_id = id.to_string();
        let thread_id = response_id.clone();
        std::thread::spawn(move || {
            let manager = Manager::global();
            if let Err(error) = manager.download_blocking(&thread_id) {
                if let Ok(mut downloads) = manager.downloads.lock() {
                    if let Some(state) = downloads.get_mut(&thread_id) {
                        state.status = "failed".to_string();
                        state.error = Some(error);
                    }
                }
            }
        });
        Ok(serde_json::json!({"id": response_id, "status": "downloading"}))
    }

    fn update_progress(&self, id: &str, downloaded: u64, total: u64) {
        if let Ok(mut downloads) = self.downloads.lock() {
            if let Some(state) = downloads.get_mut(id) {
                state.downloaded = downloaded;
                state.total = total;
            }
        }
    }

    fn download_blocking(&self, id: &str) -> Result<(), String> {
        let spec = CATALOG
            .iter()
            .find(|spec| spec.id == id)
            .ok_or("未知模型")?;
        let directory = self.model_dir(spec);
        fs::create_dir_all(&directory).map_err(|e| format!("创建模型目录失败: {e}"))?;
        let final_path = self.model_path(spec);
        let part_path = final_path.with_extension("gguf.part");
        if part_path.exists() {
            let _ = fs::remove_file(&part_path);
        }

        // ModelScope's CDN rejects some TLS fingerprints even with a browser UA.
        // curl is the most reliable transport here and is present on the hosts
        // DigiLegacy targets; progress is polled from the growing part file.
        let log_path = directory.join("download.log");
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|e| format!("打开下载日志失败: {e}"))?;
        let mut child = Command::new("curl")
            .arg("-L")
            .arg("--fail")
            .arg("--retry")
            .arg("3")
            .arg("--retry-delay")
            .arg("5")
            .arg("--connect-timeout")
            .arg("30")
            .arg("-o")
            .arg(&part_path)
            .arg(spec.download_url)
            .stdout(Stdio::null())
            .stderr(Stdio::from(log))
            .spawn()
            .map_err(|e| format!("启动 curl 下载失败: {e}"))?;
        let total = spec.size_bytes;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() {
                        return Err(format!(
                            "下载源返回失败（curl exit {}）；日志 {}",
                            status.code().unwrap_or(-1),
                            log_path.display()
                        ));
                    }
                    break;
                }
                Ok(None) => {
                    let downloaded = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
                    self.update_progress(id, downloaded, total);
                    std::thread::sleep(Duration::from_millis(400));
                }
                Err(error) => return Err(format!("等待下载进程失败: {error}")),
            }
        }

        let downloaded = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
        let digest = hash_file(&part_path)?;
        if digest != spec.sha256 {
            let _ = fs::remove_file(&part_path);
            return Err(format!(
                "SHA256 不匹配: 期望 {}，实际 {}",
                spec.sha256, digest
            ));
        }
        // Windows refuses to rename over an existing file (e.g. a stale copy
        // that failed checksum earlier); clear it first.
        let _ = fs::remove_file(&final_path);
        fs::rename(&part_path, &final_path).map_err(|e| format!("落盘失败: {e}"))?;
        fs::write(self.marker_path(spec), format!("{}\n", spec.sha256))
            .map_err(|e| format!("写入校验标记失败: {e}"))?;
        self.update_progress(id, downloaded, total);
        if let Ok(mut downloads) = self.downloads.lock() {
            if let Some(state) = downloads.get_mut(id) {
                state.status = "ready".to_string();
                state.downloaded = downloaded;
                state.total = total;
                state.error = None;
            }
        }
        Ok(())
    }

    pub fn activate(&self, id: &str) -> Result<serde_json::Value, LocalModelError> {
        let _activation = self
            .activation
            .lock()
            .map_err(|_| LocalModelError::new("INTERNAL", "本地模型启用锁失败"))?;
        let spec = CATALOG
            .iter()
            .find(|spec| spec.id == id)
            .ok_or_else(|| LocalModelError::new("NOT_FOUND", format!("未知本地模型: {id}")))?;
        if !self.is_verified(spec) {
            return Err(LocalModelError::new(
                "CONFLICT",
                "模型尚未下载并通过 SHA256 校验",
            ));
        }
        let path = self.model_path(spec);
        if let Some(active) = self.read_active() {
            if active.id == spec.id && self.probe_active(&active).is_some() {
                self.write_active(
                    spec,
                    &path,
                    active_port(&active).unwrap_or(DEFAULT_PORT),
                    active.pid,
                )
                .map_err(|error| LocalModelError::new("IO", error))?;
                return Ok(self.status());
            }
            if let Some(pid) = active.pid {
                terminate_pid(pid);
            }
        }
        if let Some((active_id, port)) = self.running() {
            if active_id == spec.id {
                self.write_active(spec, &path, port, None)
                    .map_err(|error| LocalModelError::new("IO", error))?;
                return Ok(self.status());
            }
        }

        // A marker alone is not proof: verify the bytes before spending time
        // loading a corrupted file into a sidecar.
        let digest = hash_file(&path).map_err(|error| LocalModelError::new("IO", error))?;
        if digest != spec.sha256 {
            let _ = fs::remove_file(self.marker_path(spec));
            return Err(LocalModelError::new(
                "CORRUPT_DATA",
                format!(
                    "模型文件 SHA256 校验失败: 期望 {}，实际 {}；文件已标记为未完成，请重新下载",
                    spec.sha256, digest
                ),
            ));
        }

        self.stop_runtime();
        let script = self
            .find_server_script()
            .map_err(|error| LocalModelError::new("PROVIDER_ERROR", error))?;
        let port = self
            .free_port(DEFAULT_PORT)
            .map_err(|error| LocalModelError::new("INTERNAL", error))?;
        let log_path = self.root.join("runtime.log");
        let python_candidates: Vec<String> = match std::env::var("DIGILEGACY_PYTHON")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
        {
            Some(explicit) => vec![explicit],
            None => vec!["python3".to_string(), "python".to_string()],
        };
        let mut spawned: Option<Child> = None;
        let mut last_spawn_error = String::new();
        for python in &python_candidates {
            let log = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
                .map_err(|error| {
                    LocalModelError::new("IO", format!("打开运行时日志失败: {error}"))
                })?;
            let log_err = log.try_clone().map_err(|error| {
                LocalModelError::new("IO", format!("复制日志句柄失败: {error}"))
            })?;
            match Command::new(python)
                .arg(&script)
                .arg("--model-path")
                .arg(&path)
                .arg("--model-id")
                .arg(spec.model_id)
                .arg("--port")
                .arg(port.to_string())
                .arg("--ctx")
                .arg(runtime_context().to_string())
                .stdout(Stdio::from(log))
                .stderr(Stdio::from(log_err))
                .spawn()
            {
                Ok(child) => {
                    spawned = Some(child);
                    break;
                }
                Err(error) => last_spawn_error = format!("{python}: {error}"),
            }
        }
        let mut child = spawned.ok_or_else(|| {
            LocalModelError::new(
                "PROVIDER_ERROR",
                format!(
                    "启动本地推理进程失败（内置 GGUF 需要 Python 3 及 fastapi、uvicorn、jinja2、llama-cpp-python；也可改用本机 Ollama/LM Studio）：{last_spawn_error}"
                ),
            )
        })?;
        let child_pid = child.id();
        let deadline = Instant::now() + Duration::from_secs(45);
        while Instant::now() < deadline {
            if let Ok(Some(status)) = child.try_wait() {
                let code = status.code().unwrap_or(-1);
                let log_text = fs::read_to_string(&log_path).unwrap_or_default();
                let tail: String = log_text
                    .lines()
                    .rev()
                    .filter(|line| !line.trim().is_empty())
                    .take(2)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join(" | ");
                let tail = if tail.chars().count() > 240 {
                    tail.chars().take(240).collect::<String>() + "…"
                } else {
                    tail
                };
                let detail = if tail.is_empty() {
                    String::new()
                } else {
                    format!("：{tail}")
                };
                let hint = if tail.contains("No module named") {
                    "（先安装依赖：pip install fastapi uvicorn jinja2 llama-cpp-python，或改用本机 Ollama/LM Studio）"
                } else {
                    ""
                };
                return Err(LocalModelError::new(
                    "PROVIDER_ERROR",
                    format!(
                        "本地推理进程提前退出（exit {code}）{detail}{hint}；日志 {}",
                        log_path.display()
                    ),
                ));
            }
            if reqwest::blocking::get(format!("http://127.0.0.1:{port}/health"))
                .map(|response| response.status().is_success())
                .unwrap_or(false)
            {
                if let Ok(mut runtime) = self.runtime.lock() {
                    *runtime = Some(RuntimeHandle {
                        child,
                        port,
                        id: spec.id.to_string(),
                    });
                } else {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(LocalModelError::new("INTERNAL", "本地运行时状态锁失败"));
                }
                if let Err(error) = self.write_active(spec, &path, port, Some(child_pid)) {
                    self.stop_runtime();
                    return Err(LocalModelError::new("IO", error));
                }
                return Ok(self.status());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let _ = child.kill();
        let _ = child.wait();
        Err(LocalModelError::new(
            "TIMEOUT",
            format!("本地推理服务在 45 秒内未就绪；查看 {}", log_path.display()),
        ))
    }

    fn probe_active(&self, active: &ActiveConfig) -> Option<(String, u16)> {
        let port = active_port(active)?;
        let address = format!("127.0.0.1:{port}");
        std::net::TcpStream::connect_timeout(&address.parse().ok()?, Duration::from_millis(300))
            .ok()?;
        Some((active.id.clone(), port))
    }

    fn write_active(
        &self,
        spec: &ModelSpec,
        path: &Path,
        port: u16,
        pid: Option<u32>,
    ) -> Result<(), String> {
        let active = ActiveConfig {
            id: spec.id.to_string(),
            model: spec.model_id.to_string(),
            base_url: format!("http://127.0.0.1:{port}/v1"),
            api_key: "local".to_string(),
            path: path.to_string_lossy().to_string(),
            pid,
        };
        fs::create_dir_all(&self.root).map_err(|e| format!("创建模型目录失败: {e}"))?;
        fs::write(
            self.active_path(),
            serde_json::to_string_pretty(&active)
                .map_err(|e| format!("序列化启用配置失败: {e}"))?,
        )
        .map_err(|e| format!("写入启用配置失败: {e}"))
    }

    fn running(&self) -> Option<(String, u16)> {
        let mut runtime = self.runtime.lock().ok()?;
        let handle = runtime.as_mut()?;
        match handle.child.try_wait() {
            Ok(None) => Some((handle.id.clone(), handle.port)),
            _ => None,
        }
    }

    pub fn stop(&self) -> serde_json::Value {
        let _activation = self.activation.lock();
        self.stop_runtime();
        let _ = fs::remove_file(self.active_path());
        serde_json::json!({"stopped": true})
    }

    fn stop_runtime(&self) {
        if let Ok(mut runtime) = self.runtime.lock() {
            if let Some(mut handle) = runtime.take() {
                let _ = handle.child.kill();
                let _ = handle.child.wait();
                return;
            }
        }
        if let Some(active) = self.read_active() {
            if let Some(pid) = active.pid {
                terminate_pid(pid);
            }
        }
    }

    fn free_port(&self, start: u16) -> Result<u16, String> {
        for offset in 0..MAX_PORT_TRIES {
            let port = start.saturating_add(offset);
            if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
                drop(listener);
                return Ok(port);
            }
        }
        Err(format!(
            "没有可用的本地推理端口（{start}..{}）",
            start + MAX_PORT_TRIES
        ))
    }

    fn find_server_script(&self) -> Result<PathBuf, String> {
        if let Ok(path) = std::env::var("DIGILEGACY_LOCAL_MODEL_SERVER") {
            if Path::new(&path).exists() {
                return Ok(PathBuf::from(path));
            }
        }
        let mut candidates = vec![PathBuf::from("tools/local_model_server.py")];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                candidates.push(parent.join("tools/local_model_server.py"));
                candidates.push(parent.join("../tools/local_model_server.py"));
                candidates.push(parent.join("../../tools/local_model_server.py"));
            }
        }
        for candidate in candidates {
            if candidate.exists() {
                return Ok(candidate);
            }
        }
        Err("找不到 tools/local_model_server.py；请设置 DIGILEGACY_LOCAL_MODEL_SERVER".to_string())
    }
}

/// Local OpenAI-compatible inference servers that are commonly started on a
/// small personal computer. Discovery only talks to loopback addresses.
const LOCAL_SERVICES: &[(&str, &str, u16)] = &[
    ("ollama", "Ollama", 11434),
    ("lm-studio", "LM Studio", 1234),
    ("llama-cpp", "llama.cpp", 8080),
    ("vllm", "vLLM", 8000),
];

const PROBE_TIMEOUT_MS: u64 = 1200;
const MAX_PROBE_BODY: usize = 512 * 1024;
const MAX_DISCOVERED_MODELS: usize = 80;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiscoveredModelDetail {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    parameter_size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantization: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    size_bytes: Option<u64>,
}

enum V1Probe {
    Models(Vec<String>),
    AuthRequired,
}

enum HealthProbe {
    Ready,
    Loading,
}

fn local_probe_client() -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(PROBE_TIMEOUT_MS))
        .no_proxy()
        // Loopback-only probes must never be bounced elsewhere by a redirect.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()
}

fn http_get_local(
    client: &reqwest::blocking::Client,
    port: u16,
    path: &str,
) -> Option<(u16, Vec<u8>)> {
    let response = client
        .get(format!("http://127.0.0.1:{port}{path}"))
        .send()
        .ok()?;
    let status = response.status().as_u16();
    if response
        .content_length()
        .is_some_and(|len| len > MAX_PROBE_BODY as u64)
    {
        return None;
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_PROBE_BODY as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_PROBE_BODY {
        return None;
    }
    Some((status, bytes))
}

fn non_empty_str(value: Option<&serde_json::Value>) -> Option<String> {
    value
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// `GET /api/tags` — Ollama's native model list, which keeps per-model
/// details (parameter size, quantization, family, size) that `/v1/models`
/// drops, and also answers on deployments that do not expose `/v1`.
fn probe_ollama_native(
    client: &reqwest::blocking::Client,
    port: u16,
) -> Option<(Vec<String>, Vec<DiscoveredModelDetail>)> {
    let (status, body) = http_get_local(client, port, "/api/tags")?;
    if status != 200 {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&body).ok()?;
    let rows = json.get("models")?.as_array()?;
    let mut models: Vec<String> = Vec::new();
    let mut details: Vec<DiscoveredModelDetail> = Vec::new();
    for row in rows {
        let Some(id) = non_empty_str(row.get("name")).or_else(|| non_empty_str(row.get("model")))
        else {
            continue;
        };
        let info = row.get("details");
        details.push(DiscoveredModelDetail {
            id: id.clone(),
            parameter_size: non_empty_str(info.and_then(|value| value.get("parameter_size"))),
            quantization: non_empty_str(info.and_then(|value| value.get("quantization_level"))),
            family: non_empty_str(info.and_then(|value| value.get("family"))),
            size_bytes: row.get("size").and_then(serde_json::Value::as_u64),
        });
        models.push(id);
    }
    models.sort();
    models.dedup();
    models.truncate(MAX_DISCOVERED_MODELS);
    details.sort_by(|left, right| left.id.cmp(&right.id));
    details.dedup_by(|left, right| left.id == right.id);
    details.truncate(MAX_DISCOVERED_MODELS);
    Some((models, details))
}

fn probe_ollama_version(client: &reqwest::blocking::Client, port: u16) -> Option<String> {
    let (status, body) = http_get_local(client, port, "/api/version")?;
    if status != 200 {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&body).ok()?;
    non_empty_str(json.get("version"))
}

/// `GET /v1/models` — the OpenAI-compatible list. 401/403 means the server is
/// alive but wants an API key (for example `llama-server --api-key …`).
fn probe_v1_models(client: &reqwest::blocking::Client, port: u16) -> Option<V1Probe> {
    let (status, body) = http_get_local(client, port, "/v1/models")?;
    if status == 401 || status == 403 {
        return Some(V1Probe::AuthRequired);
    }
    if status != 200 {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&body).ok()?;
    let mut models: Vec<String> = json
        .get("data")
        .and_then(serde_json::Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| non_empty_str(row.get("id")))
                .collect()
        })
        .unwrap_or_default();
    models.sort();
    models.dedup();
    models.truncate(MAX_DISCOVERED_MODELS);
    Some(V1Probe::Models(models))
}

/// `GET /health` — llama.cpp answers 200 `{"status":"ok"}` once the model is
/// loaded and 503 `{"error":{"message":"Loading model"}}` while it is still
/// loading; vLLM answers 200 with an empty body when ready.
fn probe_health(client: &reqwest::blocking::Client, port: u16) -> Option<HealthProbe> {
    let (status, body) = http_get_local(client, port, "/health")?;
    match status {
        200 => Some(HealthProbe::Ready),
        503 => {
            let text = String::from_utf8_lossy(&body).to_ascii_lowercase();
            text.contains("loading").then_some(HealthProbe::Loading)
        }
        _ => None,
    }
}

fn probe_local_service(id: &str, name: &str, port: u16) -> Option<serde_json::Value> {
    let client = local_probe_client()?;
    let mut probe = "openai-models";
    let mut status = "ready";
    let mut models: Vec<String> = Vec::new();
    let mut model_details: Vec<DiscoveredModelDetail> = Vec::new();
    let mut detected = false;

    if id == "ollama" {
        if let Some((names, details)) = probe_ollama_native(&client, port) {
            probe = "ollama-tags";
            models = names;
            model_details = details;
            detected = true;
        }
    }
    if !detected {
        match probe_v1_models(&client, port) {
            Some(V1Probe::Models(names)) => {
                models = names;
                detected = true;
            }
            Some(V1Probe::AuthRequired) => {
                status = "auth_required";
                detected = true;
            }
            None => {
                // The OpenAI list failed: the server may still be loading its
                // model (llama.cpp 503) or ready without exposing a list.
                probe = "health";
                match probe_health(&client, port) {
                    Some(HealthProbe::Ready) => detected = true,
                    Some(HealthProbe::Loading) => {
                        status = "loading";
                        detected = true;
                    }
                    None => return None,
                }
            }
        }
    }
    let version = if id == "ollama" && detected {
        probe_ollama_version(&client, port)
    } else {
        None
    };

    let mut service = serde_json::json!({
        "id": id,
        "name": name,
        "port": port,
        "baseUrl": format!("http://127.0.0.1:{port}/v1"),
        "probe": probe,
        "status": status,
        "models": models,
    });
    if let Some(version) = version {
        service["version"] = serde_json::json!(version);
    }
    if !model_details.is_empty() {
        service["modelDetails"] = serde_json::json!(model_details);
    }
    Some(service)
}

fn discovery_targets() -> Vec<(String, String, u16)> {
    if let Ok(raw) = std::env::var("DIGILEGACY_LOCAL_MODEL_PORTS") {
        let custom: Vec<(String, String, u16)> = raw
            .split(',')
            .filter_map(|item| {
                let mut parts = item.trim().splitn(3, ':');
                let id = parts.next()?.trim();
                let name = parts.next()?.trim();
                let port = parts.next()?.trim().parse::<u16>().ok()?;
                if id.is_empty() || name.is_empty() || port == 0 {
                    return None;
                }
                Some((id.to_string(), name.to_string(), port))
            })
            .collect();
        if !custom.is_empty() {
            return custom;
        }
    }
    LOCAL_SERVICES
        .iter()
        .map(|(id, name, port)| (id.to_string(), name.to_string(), *port))
        .collect()
}

/// Probe loopback ports for OpenAI-compatible local model servers
/// (Ollama / LM Studio / llama.cpp / vLLM). Runs probes in parallel so a
/// closed port never delays the settings panel.
pub fn discover_local() -> serde_json::Value {
    let handles: Vec<_> = discovery_targets()
        .into_iter()
        .map(|(id, name, port)| std::thread::spawn(move || probe_local_service(&id, &name, port)))
        .collect();
    let mut services = Vec::new();
    for handle in handles {
        if let Ok(Some(service)) = handle.join() {
            services.push(service);
        }
    }
    serde_json::json!({ "services": services })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn test_spec() -> ModelSpec {
        ModelSpec {
            id: "test-model",
            name: "Test",
            params: "1B",
            context: 8,
            size_bytes: 8,
            sha256: "abcd",
            license: "Apache-2.0",
            description: "",
            runtime: "llama.cpp",
            file_name: "test.gguf",
            download_url: "",
            model_id: "Test",
        }
    }

    #[test]
    fn catalog_keeps_only_minicpm_models() {
        assert_eq!(CATALOG.len(), 2);
        assert!(CATALOG.iter().all(|spec| spec.id.starts_with("minicpm5-")));
        assert!(!CATALOG.iter().any(|spec| spec.id.contains("spark")));
    }

    #[test]
    fn stale_active_is_discarded() {
        let root = std::env::temp_dir().join(format!("digilegacy-lm-stale-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let manager = Manager::new(root.clone());
        fs::create_dir_all(&root).unwrap();
        fs::write(
            manager.active_path(),
            serde_json::json!({
                "id": "minicpm5-1b",
                "model": "MiniCPM5-1B-Q4_K_M",
                "baseUrl": "http://127.0.0.1:1/v1",
                "apiKey": "local",
                "path": "test.gguf",
                "pid": 999_999,
            })
            .to_string(),
        )
        .unwrap();
        manager.discard_stale_active();
        assert!(manager.read_active().is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn removed_catalog_active_is_discarded() {
        let root =
            std::env::temp_dir().join(format!("digilegacy-lm-removed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let manager = Manager::new(root.clone());
        fs::create_dir_all(&root).unwrap();
        fs::write(
            manager.active_path(),
            serde_json::json!({
                "id": "spark-x2.5-1.7b",
                "model": "Spark-X2.5-1.7B-Q4_K_M",
                "baseUrl": "http://127.0.0.1:1/v1",
                "apiKey": "local",
                "path": "spark.gguf",
                "pid": 999_999,
            })
            .to_string(),
        )
        .unwrap();
        manager.discard_stale_active();
        assert!(manager.read_active().is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn corrupt_active_is_discarded() {
        let root =
            std::env::temp_dir().join(format!("digilegacy-lm-corrupt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let manager = Manager::new(root.clone());
        fs::create_dir_all(&root).unwrap();
        fs::write(manager.active_path(), "{corrupt").unwrap();
        manager.discard_stale_active();
        assert!(!manager.active_path().exists());
        assert!(manager.read_active().is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn marker_requires_matching_file_size() {
        let root = std::env::temp_dir().join(format!("digilegacy-lm-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let manager = Manager::new(root.clone());
        let spec = test_spec();
        let dir = manager.model_dir(&spec);
        fs::create_dir_all(&dir).unwrap();
        fs::write(manager.model_path(&spec), b"short").unwrap();
        fs::write(manager.marker_path(&spec), spec.sha256).unwrap();
        assert!(!manager.is_verified(&spec));

        fs::write(manager.model_path(&spec), b"12345678").unwrap();
        assert!(manager.is_verified(&spec));
        let _ = fs::remove_dir_all(root);
    }
    type MockRoute = (&'static str, u16, &'static str);

    /// Minimal loopback HTTP mock: answers every request from `routes`
    /// (path → status/body), 404 for anything else. Thread lives until the
    /// test process exits; each test binds its own ephemeral port.
    fn spawn_models_mock(routes: Vec<MockRoute>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 1024];
                let read = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..read]);
                let target = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");
                let path = target.split('?').next().unwrap_or(target);
                let (status, body) = routes
                    .iter()
                    .find(|(route, _, _)| *route == path)
                    .map(|(_, status, body)| (*status, *body))
                    .unwrap_or((404, r#"{"error":"not found"}"#));
                let reason = match status {
                    200 => "OK",
                    302 => "Found",
                    401 => "Unauthorized",
                    403 => "Forbidden",
                    503 => "Service Unavailable",
                    _ => "Error",
                };
                let mut head = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
                    body.len()
                );
                if status == 302 {
                    head.push_str("Location: http://example.com/elsewhere\r\n");
                }
                head.push_str("\r\n");
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body.as_bytes());
            }
        });
        port
    }

    #[test]
    fn discovery_parses_openai_models_and_ignores_closed_port() {
        let port = spawn_models_mock(vec![(
            "/v1/models",
            200,
            r#"{"data":[{"id":"qwen-local"},{"id":"llama-local"},{"id":"qwen-local"}]}"#,
        )]);
        // Ollama id with no native /api/tags falls back to the OpenAI list.
        let service = probe_local_service("ollama", "Ollama", port).unwrap();
        assert_eq!(service["baseUrl"], format!("http://127.0.0.1:{port}/v1"));
        assert_eq!(service["probe"], "openai-models");
        assert_eq!(service["status"], "ready");
        assert_eq!(service["models"][0], "llama-local");
        assert_eq!(service["models"][1], "qwen-local");
        assert_eq!(service["models"].as_array().unwrap().len(), 2);
        assert!(service.get("version").is_none());
        assert!(service.get("modelDetails").is_none());
        // Port 1 is closed/unbindable for a regular listener; discovery must skip it.
        assert!(probe_local_service("closed", "Closed", 1).is_none());
    }

    #[test]
    fn discovery_prefers_ollama_native_tags_and_version() {
        let port = spawn_models_mock(vec![
            (
                "/api/tags",
                200,
                r#"{"models":[
                    {"name":"qwen2.5:1.5b","model":"qwen2.5:1.5b","size":986308096,
                     "details":{"family":"qwen2","parameter_size":"1.5B","quantization_level":"Q4_K_M"}},
                    {"name":"llama3.2:latest","model":"llama3.2:latest","size":2019393189,
                     "details":{"family":"llama","parameter_size":"3.2B","quantization_level":"Q4_K_M"}}
                ]}"#,
            ),
            ("/api/version", 200, r#"{"version":"0.5.7"}"#),
        ]);
        let service = probe_local_service("ollama", "Ollama", port).unwrap();
        assert_eq!(service["probe"], "ollama-tags");
        assert_eq!(service["status"], "ready");
        assert_eq!(service["version"], "0.5.7");
        assert_eq!(
            service["models"],
            serde_json::json!(["llama3.2:latest", "qwen2.5:1.5b"])
        );
        let details = service["modelDetails"].as_array().unwrap();
        assert_eq!(details.len(), 2);
        assert_eq!(details[0]["id"], "llama3.2:latest");
        assert_eq!(details[0]["parameterSize"], "3.2B");
        assert_eq!(details[0]["quantization"], "Q4_K_M");
        assert_eq!(details[0]["family"], "llama");
        assert_eq!(details[0]["sizeBytes"], 2019393189u64);
        assert_eq!(details[1]["id"], "qwen2.5:1.5b");
        assert_eq!(details[1]["parameterSize"], "1.5B");
    }

    #[test]
    fn discovery_reports_llama_cpp_loading_via_health() {
        let port = spawn_models_mock(vec![
            (
                "/v1/models",
                503,
                r#"{"error":{"code":503,"message":"Loading model","type":"unavailable_error"}}"#,
            ),
            (
                "/health",
                503,
                r#"{"error":{"code":503,"message":"Loading model","type":"unavailable_error"}}"#,
            ),
        ]);
        let service = probe_local_service("llama-cpp", "llama.cpp", port).unwrap();
        assert_eq!(service["probe"], "health");
        assert_eq!(service["status"], "loading");
        assert!(service["models"].as_array().unwrap().is_empty());
        assert!(service.get("version").is_none());
    }

    #[test]
    fn discovery_marks_api_key_protected_servers() {
        let port = spawn_models_mock(vec![
            ("/v1/models", 401, r#"{"error":"unauthorized"}"#),
            // /health is public on llama.cpp; it must not mask the missing key.
            ("/health", 200, r#"{"status":"ok"}"#),
        ]);
        let service = probe_local_service("llama-cpp", "llama.cpp", port).unwrap();
        assert_eq!(service["probe"], "openai-models");
        assert_eq!(service["status"], "auth_required");
        assert!(service["models"].as_array().unwrap().is_empty());
    }

    #[test]
    fn discovery_falls_back_to_health_for_ready_servers_without_a_model_list() {
        let port = spawn_models_mock(vec![("/health", 200, r#"{"status":"ok"}"#)]);
        let service = probe_local_service("llama-cpp", "llama.cpp", port).unwrap();
        assert_eq!(service["probe"], "health");
        assert_eq!(service["status"], "ready");
        assert!(service["models"].as_array().unwrap().is_empty());
    }

    #[test]
    fn discovery_does_not_follow_redirects() {
        let port = spawn_models_mock(vec![
            ("/v1/models", 302, ""),
            ("/health", 404, r#"{"error":"not found"}"#),
        ]);
        assert!(probe_local_service("llama-cpp", "llama.cpp", port).is_none());
    }
}
