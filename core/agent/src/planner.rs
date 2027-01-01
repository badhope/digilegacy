//! AGT-05: task-to-steps planner.
//!
//! Any OpenAI-compatible chat endpoint can be configured (DeepSeek by default).
//! The planner never executes tools: it only proposes registered calls, and the
//! caller must review or start the run. Writes still create approvals.

use std::env;
use std::fs;
use std::io::Read;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use digilegacy_contracts::{resolve_tool, TOOLS};

const MAX_STEPS: usize = 20;
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanStep {
    pub tool: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub cost_micros: i64,
    pub priced: bool,
}

impl Usage {
    fn from_provider(value: Option<&Value>, config: &PlannerConfig) -> Self {
        let tokens_in = value
            .and_then(|v| v.get("prompt_tokens").or_else(|| v.get("input_tokens")))
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0);
        let tokens_out = value
            .and_then(|v| {
                v.get("completion_tokens")
                    .or_else(|| v.get("output_tokens"))
            })
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0);
        let priced = tokens_in + tokens_out > 0
            && (config.input_cost_micros_per_million > 0
                || config.output_cost_micros_per_million > 0);
        let cost_micros = if priced {
            let input = tokens_in.saturating_mul(config.input_cost_micros_per_million) / 1_000_000;
            let output =
                tokens_out.saturating_mul(config.output_cost_micros_per_million) / 1_000_000;
            input.saturating_add(output)
        } else {
            0
        };
        Self {
            tokens_in,
            tokens_out,
            cost_micros,
            priced,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub steps: Vec<PlanStep>,
    pub model: String,
    pub usage: Usage,
}

#[derive(Debug, Clone)]
pub struct PlannerConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub timeout: Duration,
    pub input_cost_micros_per_million: i64,
    pub output_cost_micros_per_million: i64,
}

fn load_active_local_config() -> Option<Value> {
    let path = env::var("DIGILEGACY_LOCAL_MODEL_CONFIG")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "data/models/active.json".to_string());
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn effective_timeout(seconds: Option<u64>, local_model: bool) -> u64 {
    seconds
        .unwrap_or(if local_model { 180 } else { 30 })
        .clamp(5, 300)
}

/// Loopback and private-network endpoints are typically models running on the
/// same small computer (Ollama / LM Studio / llama.cpp) or on the home LAN.
/// They need the longer local-inference timeout budget.
fn is_local_endpoint(base_url: &str) -> bool {
    let trimmed = base_url.trim();
    let after_scheme = trimmed.split("://").nth(1).unwrap_or(trimmed);
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host = if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        authority
            .rsplit_once(':')
            .filter(|(_, port)| port.chars().all(|value| value.is_ascii_digit()))
            .map(|(host, _)| host)
            .unwrap_or(authority)
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".local") || host.ends_with(".localhost") {
        return true;
    }
    host.parse::<std::net::IpAddr>()
        .map(|ip| match ip {
            std::net::IpAddr::V4(ip) => ip.is_loopback() || ip.is_private(),
            std::net::IpAddr::V6(ip) => ip.is_loopback(),
        })
        .unwrap_or(false)
}

impl PlannerConfig {
    /// Build a config from a saved LLM connection. The endpoint and credential
    /// come from the encrypted connection row; timeout and pricing still follow
    /// the same environment overrides as the env-managed planner.
    pub fn from_connection(base_url: String, api_key: String, model: String) -> Self {
        let requested_timeout = env::var("DIGILEGACY_LLM_TIMEOUT_SECS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok());
        let timeout = effective_timeout(requested_timeout, is_local_endpoint(&base_url));
        let input_cost_micros_per_million =
            env::var("DIGILEGACY_LLM_INPUT_COST_MICROS_PER_MILLION")
                .ok()
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(0)
                .max(0);
        let output_cost_micros_per_million =
            env::var("DIGILEGACY_LLM_OUTPUT_COST_MICROS_PER_MILLION")
                .ok()
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(0)
                .max(0);
        Self {
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            api_key,
            model,
            timeout: Duration::from_secs(timeout),
            input_cost_micros_per_million,
            output_cost_micros_per_million,
        }
    }

    pub fn from_env() -> Result<Self, PlannerError> {
        let env_base_url = env::var("DIGILEGACY_LLM_BASE_URL").unwrap_or_default();
        let env_api_key = env::var("DIGILEGACY_LLM_API_KEY").unwrap_or_default();
        let active = if env_base_url.trim().is_empty() || env_api_key.trim().is_empty() {
            load_active_local_config()
        } else {
            None
        };
        let base_url = if env_base_url.trim().is_empty() {
            active
                .as_ref()
                .and_then(|value| value.get("baseUrl"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        } else {
            env_base_url
        };
        let api_key = if env_api_key.trim().is_empty() {
            active
                .as_ref()
                .and_then(|value| value.get("apiKey"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        } else {
            env_api_key
        };
        if base_url.trim().is_empty() || api_key.trim().is_empty() {
            return Err(PlannerError::NotConfigured(
                "未配置规划器：设置 DIGILEGACY_LLM_BASE_URL 与 DIGILEGACY_LLM_API_KEY，或先启用本地模型".to_string(),
            ));
        }
        let model = env::var("DIGILEGACY_LLM_MODEL")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                active
                    .as_ref()
                    .and_then(|value| value.get("model"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "deepseek-chat".to_string());
        let requested_timeout = env::var("DIGILEGACY_LLM_TIMEOUT_SECS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok());
        let timeout = effective_timeout(
            requested_timeout,
            active.is_some() || is_local_endpoint(&base_url),
        );
        let input_cost_micros_per_million =
            env::var("DIGILEGACY_LLM_INPUT_COST_MICROS_PER_MILLION")
                .ok()
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(0)
                .max(0);
        let output_cost_micros_per_million =
            env::var("DIGILEGACY_LLM_OUTPUT_COST_MICROS_PER_MILLION")
                .ok()
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(0)
                .max(0);
        Ok(Self {
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            api_key,
            model,
            timeout: Duration::from_secs(timeout),
            input_cost_micros_per_million,
            output_cost_micros_per_million,
        })
    }
}

#[derive(Debug, Clone)]
pub enum PlannerError {
    NotConfigured(String),
    Network(String),
    Timeout(String),
    Auth(String),
    Provider(String),
    Invalid(String),
}

impl PlannerError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotConfigured(_) => "UNSUPPORTED",
            Self::Network(_) => "NETWORK",
            Self::Timeout(_) => "TIMEOUT",
            Self::Auth(_) => "PROVIDER_AUTH",
            Self::Provider(_) => "PROVIDER_ERROR",
            Self::Invalid(_) => "INVALID_ARGS",
        }
    }

    pub fn message(&self) -> String {
        match self {
            Self::NotConfigured(message)
            | Self::Network(message)
            | Self::Timeout(message)
            | Self::Auth(message)
            | Self::Provider(message)
            | Self::Invalid(message) => message.clone(),
        }
    }
}

fn tool_catalog() -> String {
    TOOLS
        .iter()
        .map(|tool| {
            format!(
                "### {}\ncommand: {}\npermission: {}\n{}\ninput schema: {}",
                tool.name, tool.command, tool.permission, tool.description, tool.input_schema
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn system_prompt(max_steps: usize, skills: &str) -> String {
    let skills = if skills.trim().is_empty() {
        String::new()
    } else {
        format!("\n\n启用的 Skills（必须遵守；不得把 Skill 当作工具名）：\n{skills}")
    };
    format!(
        "你是 DigiLegacy 数字遗产平台的计划器。把用户任务拆成可执行的工具步骤。\n\
         只能使用下方注册工具；不得编造工具名，不得调用 agent.runs.start 或 agent.approvals.decide。\n\
         最多 {max_steps} 步；只输出 JSON 对象：{{\"steps\":[{{\"tool\":\"工具名\",\"args\":{{...}}}}]}}。\n\
         args 必须符合对应 input schema。只读工具可直接读取；permission=write 的工具会由平台转人工审批，不要试图绕过。\n\n\
         注册工具：\n{}{}",
        tool_catalog(),
        skills
    )
}

fn strip_json_fence(text: &str) -> &str {
    let trimmed = text.trim();
    let without_start = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```JSON"))
        .or_else(|| trimmed.strip_prefix("```"))
        .unwrap_or(trimmed);
    without_start.trim().trim_end_matches("```").trim()
}

fn parse_plan(text: &str, max_steps: usize) -> Result<Vec<PlanStep>, PlannerError> {
    let raw = strip_json_fence(text);
    let value: Value = serde_json::from_str(raw)
        .map_err(|e| PlannerError::Invalid(format!("规划器返回不是合法 JSON: {e}")))?;
    let steps_value = value
        .get("steps")
        .cloned()
        .or_else(|| value.as_array().cloned().map(Value::Array))
        .ok_or_else(|| PlannerError::Invalid("规划器返回缺少 steps 数组".to_string()))?;
    let items = steps_value
        .as_array()
        .ok_or_else(|| PlannerError::Invalid("steps 必须是数组".to_string()))?;
    if items.is_empty() || items.len() > max_steps {
        return Err(PlannerError::Invalid(format!(
            "规划步骤数量必须在 1..={max_steps}"
        )));
    }
    let mut steps = Vec::new();
    for item in items {
        let tool = item
            .get("tool")
            .and_then(Value::as_str)
            .ok_or_else(|| PlannerError::Invalid("步骤缺少 tool".to_string()))?;
        let command = resolve_tool(tool)
            .ok_or_else(|| PlannerError::Invalid(format!("规划器选择未注册工具: {tool}")))?;
        if command == "agent.runs.start" || command == "agent.approvals.decide" {
            return Err(PlannerError::Invalid(format!(
                "规划器不允许调用编排命令: {tool}"
            )));
        }
        let args = item.get("args").cloned().unwrap_or_else(|| json!({}));
        if !args.is_object() {
            return Err(PlannerError::Invalid(format!("{tool} 的 args 必须是对象")));
        }
        steps.push(PlanStep {
            tool: tool.to_string(),
            args,
        });
    }
    Ok(steps)
}

pub fn plan_with_config(
    config: &PlannerConfig,
    task: &str,
    max_steps: usize,
) -> Result<Plan, PlannerError> {
    plan_with_config_and_skills(config, task, max_steps, "")
}

/// Same planner call with a bounded block of enabled skill instructions.
pub fn plan_with_config_and_skills(
    config: &PlannerConfig,
    task: &str,
    max_steps: usize,
    skills: &str,
) -> Result<Plan, PlannerError> {
    if task.trim().is_empty() {
        return Err(PlannerError::Invalid("任务不能为空".to_string()));
    }
    let max_steps = max_steps.clamp(1, MAX_STEPS);
    let url = if config.base_url.ends_with("/chat/completions") {
        config.base_url.clone()
    } else {
        format!("{}/chat/completions", config.base_url)
    };
    let body = json!({
        "model": config.model,
        "temperature": 0,
        "messages": [
            { "role": "system", "content": system_prompt(max_steps, skills) },
            { "role": "user", "content": task.trim() }
        ]
    });
    // Match every other outbound client: validate the URL (scheme, allowlist,
    // metadata/private IPs), pin DNS answers against rebinding, ignore system
    // proxies and never follow redirects to an unvalidated host.
    let resolved = digilegacy_security::resolve_external_url(&url).map_err(|message| {
        PlannerError::Network(format!("规划器端点未通过出站安全校验: {message}"))
    })?;
    let client = reqwest::blocking::Client::builder()
        .timeout(config.timeout)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .resolve_to_addrs(&resolved.host, &resolved.addrs)
        .build()
        .map_err(|e| PlannerError::Network(format!("创建规划器客户端失败: {e}")))?;
    let mut request = client.post(&resolved.url).json(&body);
    if !config.api_key.trim().is_empty() {
        request = request.bearer_auth(config.api_key.trim());
    }
    let response = request.send().map_err(|e| {
        if e.is_timeout() {
            PlannerError::Timeout(format!("规划器请求超时: {e}"))
        } else {
            PlannerError::Network(format!("规划器请求失败: {e}"))
        }
    })?;
    let status = response.status();
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err(PlannerError::Provider(format!(
            "规划器响应超过 {} 字节上限",
            MAX_RESPONSE_BYTES
        )));
    }
    let mut text = String::new();
    response
        .take(MAX_RESPONSE_BYTES as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|e| PlannerError::Network(format!("读取规划器响应失败: {e}")))?;
    if text.len() > MAX_RESPONSE_BYTES {
        return Err(PlannerError::Provider(format!(
            "规划器响应超过 {} 字节上限",
            MAX_RESPONSE_BYTES
        )));
    }
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(PlannerError::Auth(format!(
            "规划器拒绝认证（HTTP {}）",
            status.as_u16()
        )));
    }
    if !status.is_success() {
        let snippet: String = text.chars().take(500).collect();
        return Err(PlannerError::Provider(format!(
            "规划器返回 HTTP {}: {snippet}",
            status.as_u16()
        )));
    }
    let payload: Value = serde_json::from_str(&text)
        .map_err(|e| PlannerError::Provider(format!("规划器响应不是 JSON: {e}")))?;
    let content = payload
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            PlannerError::Provider("规划器响应缺少 choices[0].message.content".to_string())
        })?;
    let usage = Usage::from_provider(payload.get("usage"), config);
    let steps = parse_plan(content, max_steps)?;
    Ok(Plan {
        steps,
        model: config.model.clone(),
        usage,
    })
}

pub fn plan(task: &str, max_steps: usize) -> Result<Plan, PlannerError> {
    let config = PlannerConfig::from_env()?;
    plan_with_config(&config, task, max_steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_provider_usage_and_prices_it() {
        let config = PlannerConfig {
            base_url: "http://x".into(),
            api_key: "k".into(),
            model: "m".into(),
            timeout: Duration::from_secs(1),
            input_cost_micros_per_million: 1_000_000,
            output_cost_micros_per_million: 2_000_000,
        };
        let usage = Usage::from_provider(
            Some(&json!({ "prompt_tokens": 120, "completion_tokens": 45 })),
            &config,
        );
        assert_eq!(usage.tokens_in, 120);
        assert_eq!(usage.tokens_out, 45);
        assert_eq!(usage.cost_micros, 210);
        assert!(usage.priced);
        let fallback = Usage::from_provider(
            Some(&json!({ "input_tokens": 7, "output_tokens": 3 })),
            &config,
        );
        assert_eq!((fallback.tokens_in, fallback.tokens_out), (7, 3));
        assert_eq!(fallback.cost_micros, 13);
    }

    #[test]
    fn parses_object_and_rejects_unknown_tools() {
        let steps = parse_plan(r#"{"steps":[{"tool":"overview.get","args":{}}]}"#, 20).unwrap();
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].tool, "overview.get");
        assert!(matches!(
            parse_plan(r#"{"steps":[{"tool":"rm -rf","args":{}}]}"#, 20),
            Err(PlannerError::Invalid(_))
        ));
        assert!(matches!(
            parse_plan(r#"{"steps":[{"tool":"agent.runs.start"}]}"#, 20),
            Err(PlannerError::Invalid(_))
        ));
    }

    #[test]
    fn local_model_timeout_keeps_three_minutes() {
        assert_eq!(effective_timeout(None, true), 180);
        assert_eq!(effective_timeout(Some(180), true), 180);
        assert_eq!(effective_timeout(Some(500), true), 300);
        assert_eq!(effective_timeout(Some(1), false), 5);
        assert_eq!(effective_timeout(None, false), 30);
    }

    #[test]
    fn calls_openai_compatible_endpoint() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 4096];
            let _ = stream.read(&mut request);
            let content = serde_json::json!({
                "steps": [{ "tool": "overview.get", "args": {} }]
            })
            .to_string();
            let body = serde_json::json!({
                "choices": [{ "message": { "role": "assistant", "content": content } }],
                "usage": { "prompt_tokens": 10, "completion_tokens": 5 }
            })
            .to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        });
        let config = PlannerConfig {
            base_url: format!("http://{address}/v1"),
            api_key: "test-key".to_string(),
            model: "test-model".to_string(),
            timeout: Duration::from_secs(5),
            input_cost_micros_per_million: 0,
            output_cost_micros_per_million: 0,
        };
        let plan = plan_with_config(&config, "读取概览", 3).unwrap();
        assert_eq!(plan.model, "test-model");
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].tool, "overview.get");
        assert_eq!(plan.usage.tokens_in, 10);
        assert_eq!(plan.usage.tokens_out, 5);
        assert!(!plan.usage.priced);
    }

    #[test]
    fn local_endpoints_get_long_timeout_and_may_omit_api_key() {
        assert!(is_local_endpoint("http://127.0.0.1:11434/v1"));
        assert!(is_local_endpoint("http://localhost:1234/v1"));
        assert!(is_local_endpoint("http://192.168.1.20:8080/v1"));
        assert!(!is_local_endpoint("https://api.example.com/v1"));
        let local = PlannerConfig::from_connection(
            "http://127.0.0.1:11434/v1".into(),
            String::new(),
            "qwen2.5:1.5b".into(),
        );
        assert_eq!(local.timeout, Duration::from_secs(180));
        assert!(local.api_key.is_empty());
        let cloud = PlannerConfig::from_connection(
            "https://api.example.com/v1".into(),
            "k".into(),
            "m".into(),
        );
        assert_eq!(cloud.timeout, Duration::from_secs(30));
    }

    #[test]
    fn keyless_local_planner_request_has_no_authorization_header() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::{Arc, Mutex};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let captured = Arc::new(Mutex::new(String::new()));
        let sink = captured.clone();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 4096];
            let read = stream.read(&mut request).unwrap_or(0);
            *sink.lock().unwrap() = String::from_utf8_lossy(&request[..read]).to_string();
            let content = r#"{"steps":[{"tool":"overview.get","args":{}}]}"#;
            let body = serde_json::json!({
                "choices": [{ "message": { "role": "assistant", "content": content } }],
                "usage": { "prompt_tokens": 3, "completion_tokens": 2 }
            })
            .to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        });
        let config = PlannerConfig {
            base_url: format!("http://{address}/v1"),
            api_key: String::new(),
            model: "qwen2.5:1.5b".to_string(),
            timeout: Duration::from_secs(5),
            input_cost_micros_per_million: 0,
            output_cost_micros_per_million: 0,
        };
        let plan = plan_with_config(&config, "读取概览", 3).unwrap();
        assert_eq!(plan.steps[0].tool, "overview.get");
        let request = captured.lock().unwrap().to_ascii_lowercase();
        assert!(request.contains("post /v1/chat/completions"));
        assert!(!request.contains("authorization:"));
    }

    #[test]
    fn accepts_array_and_fenced_json() {
        let steps = parse_plan(
            "```json\n[{\"tool\":\"assets.list\",\"args\":{\"status\":\"all\"}}]\n```",
            20,
        )
        .unwrap();
        assert_eq!(steps[0].tool, "assets.list");
        assert_eq!(steps[0].args["status"], "all");
    }

    #[test]
    fn refuses_redirects_instead_of_following_them() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 4096];
            let _ = stream.read(&mut request);
            let response = "HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest/meta-data\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(response.as_bytes());
        });
        let config = PlannerConfig {
            base_url: format!("http://{address}/v1"),
            api_key: "test-key".to_string(),
            model: "test-model".to_string(),
            timeout: Duration::from_secs(5),
            input_cost_micros_per_million: 0,
            output_cost_micros_per_million: 0,
        };
        let error = plan_with_config(&config, "读取概览", 3).unwrap_err();
        assert!(
            matches!(error, PlannerError::Provider(ref message) if message.contains("302")),
            "unexpected error: {error:?}"
        );
    }

    #[test]
    fn refuses_non_http_and_unsafe_endpoints_before_connecting() {
        let config = PlannerConfig {
            base_url: "http://169.254.169.254/latest/meta-data".to_string(),
            api_key: String::new(),
            model: "m".to_string(),
            timeout: Duration::from_secs(1),
            input_cost_micros_per_million: 0,
            output_cost_micros_per_million: 0,
        };
        let error = plan_with_config(&config, "读取概览", 3).unwrap_err();
        assert!(
            matches!(error, PlannerError::Network(ref message) if message.contains("出站安全校验")),
            "unexpected error: {error:?}"
        );
    }
}
