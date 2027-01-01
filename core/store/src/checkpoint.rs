//! Named checkpoints (WP-13). A checkpoint is an authenticated DB copy plus
//! metadata; restore is only safe when the live Store is closed.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use digilegacy_security::backup::{
    create_backup, restore_backup, verify_backup, write_private_atomic, BackupManifest,
};

use crate::{Result, Store, StoreError};

pub const MAX_CHECKPOINTS: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckpointMeta {
    pub id: String,
    pub label: String,
    pub created_at: String,
    pub schema_version: i64,
    pub size: u64,
    pub auto: bool,
    pub db_path: String,
    pub manifest_path: String,
}

fn checkpoint_dir(dir: &Path) -> PathBuf {
    dir.join("checkpoints")
}

fn meta_path(dir: &Path, id: &str) -> PathBuf {
    checkpoint_dir(dir).join(format!("{id}.checkpoint.json"))
}

/// Snapshot the store and write metadata. The store remains open.
pub fn create_checkpoint(
    store: &Store,
    dir: &Path,
    label: &str,
    auto: bool,
    dek: Option<&[u8; 32]>,
) -> Result<CheckpointMeta> {
    if store.path() == Path::new(":memory:") {
        return Err(StoreError::State(
            "内存数据库不能创建文件检查点".to_string(),
        ));
    }
    store.wal_checkpoint()?;
    let schema_version = store.schema_version()?;
    let info = create_backup(store.path(), &checkpoint_dir(dir), schema_version, dek)
        .map_err(StoreError::State)?;
    let id = Utc::now().format("%Y%m%d-%H%M%S-%f").to_string();
    let meta = CheckpointMeta {
        id: id.clone(),
        label: label.chars().take(80).collect(),
        created_at: Utc::now().to_rfc3339(),
        schema_version,
        size: info.manifest.size,
        auto,
        db_path: info.db_path.to_string_lossy().to_string(),
        manifest_path: info.manifest_path.to_string_lossy().to_string(),
    };
    let bytes = serde_json::to_vec_pretty(&meta)
        .map_err(|e| StoreError::State(format!("序列化检查点失败: {e}")))?;
    write_private_atomic(&meta_path(dir, &id), &bytes).map_err(StoreError::State)?;
    prune(dir)?;
    Ok(meta)
}

/// Import an exported JSON backup package as a local checkpoint after
/// checking its manifest, size, SHA-256 and (when present) HMAC tag.
pub fn import_checkpoint(
    dir: &Path,
    manifest: &BackupManifest,
    db_bytes: &[u8],
    label: &str,
    dek: Option<&[u8; 32]>,
) -> Result<CheckpointMeta> {
    if manifest.format != 1 {
        return Err(StoreError::State("备份清单版本不支持".to_string()));
    }
    if manifest.size != db_bytes.len() as u64 {
        return Err(StoreError::State("备份大小与清单不一致".to_string()));
    }
    if db_bytes.is_empty() {
        return Err(StoreError::State("备份数据库为空".to_string()));
    }
    let checkpoint_dir = checkpoint_dir(dir);
    fs::create_dir_all(&checkpoint_dir)
        .map_err(|e| StoreError::State(format!("创建检查点目录失败: {e}")))?;
    let id = Utc::now().format("%Y%m%d-%H%M%S-%f").to_string();
    let manifest_bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|e| StoreError::State(format!("序列化导入清单失败: {e}")))?;
    let mut temp_db = tempfile::Builder::new()
        .prefix(".import-")
        .suffix(".db")
        .tempfile_in(&checkpoint_dir)
        .map_err(|e| StoreError::State(format!("创建导入临时文件失败: {e}")))?;
    temp_db.write_all(db_bytes)?;
    temp_db
        .as_file()
        .sync_all()
        .map_err(|e| StoreError::State(format!("同步导入备份失败: {e}")))?;
    let mut temp_manifest = tempfile::Builder::new()
        .prefix(".import-")
        .suffix(".json")
        .tempfile_in(&checkpoint_dir)
        .map_err(|e| StoreError::State(format!("创建导入清单临时文件失败: {e}")))?;
    temp_manifest.write_all(&manifest_bytes)?;
    temp_manifest
        .as_file()
        .sync_all()
        .map_err(|e| StoreError::State(format!("同步导入清单失败: {e}")))?;
    if let Err(error) = verify_backup(temp_db.path(), temp_manifest.path(), dek) {
        return Err(StoreError::State(format!("导入备份校验失败: {error}")));
    }
    let db_path = checkpoint_dir.join(format!("imported-{id}.db"));
    let manifest_path = checkpoint_dir.join(format!("imported-{id}.backup.json"));
    temp_db
        .persist(&db_path)
        .map_err(|e| StoreError::State(format!("保存导入备份失败: {}", e.error)))?;
    temp_manifest
        .persist(&manifest_path)
        .map_err(|e| StoreError::State(format!("保存导入清单失败: {}", e.error)))?;
    let meta = CheckpointMeta {
        id: id.clone(),
        label: label.chars().take(80).collect(),
        created_at: Utc::now().to_rfc3339(),
        schema_version: manifest.schema_version,
        size: manifest.size,
        auto: false,
        db_path: db_path.to_string_lossy().to_string(),
        manifest_path: manifest_path.to_string_lossy().to_string(),
    };
    let bytes = serde_json::to_vec_pretty(&meta)
        .map_err(|e| StoreError::State(format!("序列化检查点失败: {e}")))?;
    write_private_atomic(&meta_path(dir, &id), &bytes).map_err(StoreError::State)?;
    prune(dir)?;
    Ok(meta)
}

pub fn list_checkpoints(dir: &Path) -> Vec<CheckpointMeta> {
    let d = checkpoint_dir(dir);
    let Ok(entries) = fs::read_dir(d) else {
        return Vec::new();
    };
    let mut out: Vec<CheckpointMeta> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.ends_with(".checkpoint.json"))
            .unwrap_or(false)
        {
            continue;
        }
        if let Ok(bytes) = fs::read(&path) {
            if let Ok(meta) = serde_json::from_slice::<CheckpointMeta>(&bytes) {
                out.push(meta);
            }
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}

fn prune(dir: &Path) -> Result<()> {
    let mut list = list_checkpoints(dir);
    if list.len() <= MAX_CHECKPOINTS {
        return Ok(());
    }
    list.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    let remove = list.len().saturating_sub(MAX_CHECKPOINTS);
    for meta in list.into_iter().take(remove) {
        let _ = fs::remove_file(&meta.db_path);
        let _ = fs::remove_file(&meta.manifest_path);
        let _ = fs::remove_file(meta_path(dir, &meta.id));
    }
    Ok(())
}

/// Verify a checkpoint without writing.
pub fn verify_checkpoint(meta: &CheckpointMeta, dek: Option<&[u8; 32]>) -> Result<()> {
    verify_backup(
        Path::new(&meta.db_path),
        Path::new(&meta.manifest_path),
        dek,
    )
    .map(|_| ())
    .map_err(StoreError::State)
}

/// Restore into a target path. The caller must close the live DB first.
pub fn restore_checkpoint(
    meta: &CheckpointMeta,
    target: &Path,
    dek: Option<&[u8; 32]>,
) -> Result<()> {
    restore_backup(
        Path::new(&meta.db_path),
        Path::new(&meta.manifest_path),
        target,
        dek,
    )
    .map(|_| ())
    .map_err(StoreError::State)
}

/// A restore request written next to the live database. The running server
/// does not close its SQLite connections mid-request; the restore is applied
/// before the next Store::open so a crash can never leave a half-swapped DB.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RestorePending {
    pub checkpoint_id: String,
    pub label: String,
    pub created_at: String,
    pub requested_at: String,
}

fn pending_path(dir: &Path) -> PathBuf {
    dir.join(".restore-pending.json")
}

pub fn schedule_restore(meta: &CheckpointMeta, dir: &Path) -> Result<RestorePending> {
    let pending = RestorePending {
        checkpoint_id: meta.id.clone(),
        label: meta.label.clone(),
        created_at: meta.created_at.clone(),
        requested_at: Utc::now().to_rfc3339(),
    };
    let bytes = serde_json::to_vec_pretty(&pending)
        .map_err(|e| StoreError::State(format!("序列化恢复请求失败: {e}")))?;
    fs::create_dir_all(dir)?;
    write_private_atomic(&pending_path(dir), &bytes).map_err(StoreError::State)?;
    Ok(pending)
}

pub fn pending_restore(dir: &Path) -> Option<RestorePending> {
    let bytes = fs::read(pending_path(dir)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn sqlite_sidecar_path(db_path: &Path, suffix: &str) -> PathBuf {
    let mut name = db_path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Apply a scheduled restore into `db_path`. Must run before the live DB is
/// opened. Removes stale WAL/SHM files first so SQLite cannot replay old WAL
/// frames onto the restored database.
pub fn apply_pending_restore(
    db_path: &Path,
    dir: &Path,
    dek: Option<&[u8; 32]>,
) -> Result<Option<RestorePending>> {
    let path = pending_path(dir);
    if !path.exists() {
        return Ok(None);
    }
    let pending: RestorePending = serde_json::from_slice(&fs::read(&path)?)
        .map_err(|e| StoreError::State(format!("恢复请求格式无效: {e}")))?;
    let meta = list_checkpoints(dir)
        .into_iter()
        .find(|item| item.id == pending.checkpoint_id)
        .ok_or_else(|| {
            StoreError::State(format!("找不到要恢复的检查点: {}", pending.checkpoint_id))
        })?;
    verify_checkpoint(&meta, dek)?;
    if db_path != Path::new(":memory:") {
        let _ = fs::remove_file(sqlite_sidecar_path(db_path, "-wal"));
        let _ = fs::remove_file(sqlite_sidecar_path(db_path, "-shm"));
        restore_checkpoint(&meta, db_path, dek)?;
    }
    let _ = fs::remove_file(&path);
    Ok(Some(pending))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    fn temp_dir(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "dgl_ckpt_{tag}_{}_{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn import_checkpoint_accepts_verified_backup_and_rejects_tampering() {
        let dir = temp_dir("import");
        let db = dir.join("live.db");
        std::fs::write(&db, b"encrypted-backup-bytes").unwrap();
        let dek = [4u8; 32];
        let info = create_backup(&db, &dir.join("backups"), 22, Some(&dek)).unwrap();
        let bytes = std::fs::read(&info.db_path).unwrap();
        let meta = import_checkpoint(&dir, &info.manifest, &bytes, "导入备份", Some(&dek)).unwrap();
        assert_eq!(meta.schema_version, 22);
        assert_eq!(meta.label, "导入备份");
        verify_checkpoint(&meta, Some(&dek)).unwrap();

        let mut tampered = bytes.clone();
        tampered[0] ^= 0xff;
        assert!(import_checkpoint(&dir, &info.manifest, &tampered, "坏备份", Some(&dek)).is_err());
        let mut wrong_size_manifest = info.manifest.clone();
        wrong_size_manifest.size += 1;
        assert!(
            import_checkpoint(&dir, &wrong_size_manifest, &bytes, "大小不符", Some(&dek)).is_err()
        );
        let mut wrong_mac_manifest = info.manifest.clone();
        wrong_mac_manifest.mac = Some("00".repeat(32));
        assert!(
            import_checkpoint(&dir, &wrong_mac_manifest, &bytes, "认证不符", Some(&dek)).is_err()
        );
    }

    #[test]
    fn create_list_verify_and_restore() {
        let dir = temp_dir("roundtrip");
        let db = dir.join("live.db");
        let store = Store::open(&db, None).unwrap();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO app_settings (key,value,updated_at) VALUES ('k','v','now')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let meta = create_checkpoint(&store, &dir, "手动检查点", false, None).unwrap();
        assert_eq!(list_checkpoints(&dir).len(), 1);
        verify_checkpoint(&meta, None).unwrap();
        let target = dir.join("restored.db");
        restore_checkpoint(&meta, &target, None).unwrap();
        drop(store);
        let restored = Store::open(&target, None).unwrap();
        let value: String = restored
            .read(|conn| {
                conn.query_row("SELECT value FROM app_settings WHERE key='k'", [], |r| {
                    r.get(0)
                })
            })
            .unwrap();
        assert_eq!(value, "v");
        drop(restored);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scheduled_restore_applies_on_next_open() {
        let dir = temp_dir("restore_pending");
        let db = dir.join("live.db");
        let store = Store::open(&db, None).unwrap();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO platforms (id, name, category) VALUES (1, 'Demo', 'account')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO digital_assets (platform_id, category, created_at, updated_at, status)
                     VALUES (1, 'account', '2026-12-25T00:00:00Z', '2026-12-25T00:00:00Z', 'active')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let meta = create_checkpoint(&store, &dir, "before-change", false, None).unwrap();
        store
            .write(|conn| {
                conn.execute("DELETE FROM digital_assets", [])?;
                Ok(())
            })
            .unwrap();
        drop(store);
        let scheduled = schedule_restore(&meta, &dir).unwrap();
        assert_eq!(scheduled.checkpoint_id, meta.id);
        assert_eq!(pending_restore(&dir).unwrap().checkpoint_id, meta.id);
        let applied = apply_pending_restore(&db, &dir, None).unwrap().unwrap();
        assert_eq!(applied.checkpoint_id, meta.id);
        assert!(pending_restore(&dir).is_none());
        let reopened = Store::open(&db, None).unwrap();
        let count: i64 = reopened
            .read(|conn| conn.query_row("SELECT count(*) FROM digital_assets", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(count, 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
