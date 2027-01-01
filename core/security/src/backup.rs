//! Authenticated backup manifests (SEC-04).
//!
//! The database file itself is already SQLCipher/field encrypted. The manifest
//! adds SHA-256 for corruption and an HMAC over the canonical metadata using the
//! backup domain key, so swapping the DB or editing the manifest is detected.

use chrono::Utc;
use data_encoding::HEXLOWER;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::vault::{derive_domain_key, DOMAIN_BACKUP};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupManifest {
    pub format: u32,
    pub created_at: String,
    pub schema_version: i64,
    pub db_sha256: String,
    pub size: u64,
    pub mac: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BackupInfo {
    pub db_path: PathBuf,
    pub manifest_path: PathBuf,
    pub manifest: BackupManifest,
}

fn hex(bytes: &[u8]) -> String {
    HEXLOWER.encode(bytes)
}

/// Hash a file in fixed-size chunks so verifying a multi-hundred-MB database
/// does not load the whole file into memory.
fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("读取备份失败: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("读取备份失败: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn canonical(m: &BackupManifest) -> String {
    format!(
        "{}\n{}\n{}\n{}\n{}",
        m.format, m.created_at, m.schema_version, m.db_sha256, m.size
    )
}

fn mac_for(m: &BackupManifest, dek: &[u8; 32]) -> Result<String, String> {
    let key = derive_domain_key(dek, DOMAIN_BACKUP)?;
    let mut mac =
        HmacSha256::new_from_slice(key.as_ref()).map_err(|_| "HMAC 密钥初始化失败".to_string())?;
    mac.update(canonical(m).as_bytes());
    Ok(hex(&mac.finalize().into_bytes()))
}

/// Atomically write a private file: a 0600 temp file in the same directory is
/// synced and then renamed over the destination, so a crash never leaves a
/// half-written manifest/anchor/checkpoint marker behind.
pub fn write_private_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".digilegacy-")
        .tempfile_in(parent)
        .map_err(|e| format!("创建临时文件失败: {e}"))?;
    tmp.write_all(bytes)
        .map_err(|e| format!("写入备份失败: {e}"))?;
    tmp.as_file()
        .sync_all()
        .map_err(|e| format!("同步文件失败: {e}"))?;
    tmp.persist(path)
        .map_err(|e| format!("替换文件失败: {}", e.error))?;
    Ok(())
}

fn private_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_private_atomic(path, bytes)
}

/// Copy a checkpointed DB file and write a hash/MAC manifest beside it.
pub fn create_backup(
    db_path: &Path,
    backup_dir: &Path,
    schema_version: i64,
    dek: Option<&[u8; 32]>,
) -> Result<BackupInfo, String> {
    if !db_path.exists() {
        return Err("源数据库不存在".to_string());
    }
    let created_at = Utc::now().to_rfc3339();
    let stamp = Utc::now().format("%Y%m%d-%H%M%S-%3f").to_string();
    let db_target = backup_dir.join(format!("digilegacy-{stamp}.db"));
    let manifest_path = backup_dir.join(format!("digilegacy-{stamp}.backup.json"));
    fs::create_dir_all(backup_dir).map_err(|e| format!("创建备份目录失败: {e}"))?;

    // Stream the database into a private temp file and publish it atomically.
    let mut source = fs::File::open(db_path).map_err(|e| format!("读取备份失败: {e}"))?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".digilegacy-backup-")
        .tempfile_in(backup_dir)
        .map_err(|e| format!("创建备份临时文件失败: {e}"))?;
    std::io::copy(&mut source, &mut tmp).map_err(|e| format!("写入备份失败: {e}"))?;
    tmp.as_file()
        .sync_all()
        .map_err(|e| format!("同步备份失败: {e}"))?;
    tmp.persist(&db_target)
        .map_err(|e| format!("写入备份失败: {}", e.error))?;
    let db_sha256 = sha256_file(&db_target)?;
    let size = fs::metadata(&db_target)
        .map_err(|e| format!("读取备份失败: {e}"))?
        .len();

    let mut manifest = BackupManifest {
        format: 1,
        created_at,
        schema_version,
        db_sha256,
        size,
        mac: None,
    };
    if let Some(k) = dek {
        manifest.mac = Some(mac_for(&manifest, k)?);
    }
    let json = serde_json::to_vec_pretty(&manifest).map_err(|e| format!("序列化清单失败: {e}"))?;
    private_write(&manifest_path, &json)?;

    Ok(BackupInfo {
        db_path: db_target,
        manifest_path,
        manifest,
    })
}

/// Verify size, SHA-256 and (when present) HMAC without restoring anything.
pub fn verify_backup(
    db_path: &Path,
    manifest_path: &Path,
    dek: Option<&[u8; 32]>,
) -> Result<BackupManifest, String> {
    let raw = fs::read(manifest_path).map_err(|e| format!("读取备份清单失败: {e}"))?;
    let manifest: BackupManifest =
        serde_json::from_slice(&raw).map_err(|e| format!("备份清单格式无效: {e}"))?;
    if manifest.format != 1 {
        return Err("备份清单版本不支持".to_string());
    }
    let meta = fs::metadata(db_path).map_err(|e| format!("备份文件不存在: {e}"))?;
    if meta.len() != manifest.size {
        return Err("备份大小与清单不一致".to_string());
    }
    let actual = sha256_file(db_path)?;
    if actual != manifest.db_sha256 {
        return Err("备份内容哈希不一致，文件已损坏或被替换".to_string());
    }
    if let Some(expected) = &manifest.mac {
        let key = dek.ok_or("该备份需要数据密钥校验，但当前未解锁")?;
        let expected = HEXLOWER
            .decode(expected.trim().as_bytes())
            .map_err(|_| "备份认证标签格式无效".to_string())?;
        let domain_key = derive_domain_key(key, DOMAIN_BACKUP)?;
        let mut mac = HmacSha256::new_from_slice(domain_key.as_ref())
            .map_err(|_| "HMAC 密钥初始化失败".to_string())?;
        mac.update(canonical(&manifest).as_bytes());
        mac.verify_slice(&expected)
            .map_err(|_| "备份认证标签不匹配，备份可能被篡改".to_string())?;
    }
    Ok(manifest)
}

/// Verify then copy a backup to `target`. Caller must close/relocate the live DB.
pub fn restore_backup(
    db_path: &Path,
    manifest_path: &Path,
    target: &Path,
    dek: Option<&[u8; 32]>,
) -> Result<BackupManifest, String> {
    let manifest = verify_backup(db_path, manifest_path, dek)?;
    let parent = target
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("创建目标目录失败: {e}"))?;
    let mut source = fs::File::open(db_path).map_err(|e| format!("读取备份失败: {e}"))?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".digilegacy-restore-")
        .tempfile_in(parent)
        .map_err(|e| format!("创建恢复临时文件失败: {e}"))?;
    std::io::copy(&mut source, &mut tmp).map_err(|e| format!("恢复数据库失败: {e}"))?;
    tmp.as_file()
        .sync_all()
        .map_err(|e| format!("同步恢复数据库失败: {e}"))?;
    tmp.persist(target)
        .map_err(|e| format!("恢复数据库失败: {}", e.error))?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "digilegacy_backup_{tag}_{}_{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn create_verify_and_restore_roundtrip() {
        let dir = temp_dir("roundtrip");
        let db = dir.join("live.db");
        fs::write(&db, b"encrypted-db-bytes").unwrap();
        let dek = [9u8; 32];
        let info = create_backup(&db, &dir.join("backups"), 9, Some(&dek)).unwrap();
        assert!(info.db_path.exists());
        assert!(info.manifest_path.exists());
        let m = verify_backup(&info.db_path, &info.manifest_path, Some(&dek)).unwrap();
        assert_eq!(m.db_sha256, info.manifest.db_sha256);
        assert!(m.mac.is_some());

        let restored = dir.join("restored.db");
        restore_backup(&info.db_path, &info.manifest_path, &restored, Some(&dek)).unwrap();
        assert_eq!(fs::read(&restored).unwrap(), b"encrypted-db-bytes");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tampered_db_is_rejected() {
        let dir = temp_dir("tamper_db");
        let db = dir.join("live.db");
        fs::write(&db, b"good").unwrap();
        let info = create_backup(&db, &dir.join("backups"), 9, Some(&[3u8; 32])).unwrap();
        fs::write(&info.db_path, b"evil").unwrap();
        assert!(verify_backup(&info.db_path, &info.manifest_path, Some(&[3u8; 32])).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tampered_manifest_mac_is_rejected() {
        let dir = temp_dir("tamper_manifest");
        let db = dir.join("live.db");
        fs::write(&db, b"good").unwrap();
        let info = create_backup(&db, &dir.join("backups"), 9, Some(&[3u8; 32])).unwrap();
        let mut m = info.manifest.clone();
        m.mac = Some("00".repeat(32));
        fs::write(&info.manifest_path, serde_json::to_vec(&m).unwrap()).unwrap();
        assert!(verify_backup(&info.db_path, &info.manifest_path, Some(&[3u8; 32])).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
