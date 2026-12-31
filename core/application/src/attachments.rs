//! Encrypted evidence attachments attached to digital assets.
//!
//! The file bytes are stored in the SQLCipher database as a domain-encrypted
//! Base64 string (same key source as connection configs), so database copies
//! and checkpoints carry the evidence without loose files on disk. Every
//! download is vault-gated at the command layer and audited.

use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::Utc;
use digilegacy_foundation::PlatformError;
use digilegacy_security::{decrypt_field_any, encrypt_field_v2};
use digilegacy_store::StoreError;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{parse, Application};

pub const MAX_ATTACHMENT_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_ATTACHMENTS_PER_ASSET: i64 = 20;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentMeta {
    pub id: String,
    pub asset_id: String,
    pub name: String,
    pub mime: String,
    pub size: i64,
    pub sha256: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListInput {
    asset_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateInput {
    asset_id: String,
    name: String,
    mime: String,
    content_base64: String,
}

#[derive(Debug, Deserialize)]
struct IdInput {
    id: String,
}

fn map_store(error: StoreError) -> PlatformError {
    match error {
        StoreError::State(message) => PlatformError::new("STORE_NOT_READY", message),
        other => PlatformError::new("INTERNAL", other.to_string()),
    }
}

fn parse_id(raw: &str, kind: &str) -> Result<i64, PlatformError> {
    raw.trim()
        .parse::<i64>()
        .map_err(|_| PlatformError::invalid_args(format!("{kind} id 不是数字")))
}

fn row_to_meta(row: &rusqlite::Row<'_>) -> rusqlite::Result<AttachmentMeta> {
    Ok(AttachmentMeta {
        id: row.get::<_, i64>("id")?.to_string(),
        asset_id: row.get::<_, i64>("asset_id")?.to_string(),
        name: row.get("name")?,
        mime: row.get("mime")?,
        size: row.get("size")?,
        sha256: row.get("sha256")?,
        created_at: row.get("created_at")?,
    })
}

fn sanitize_name(raw: &str) -> Result<String, PlatformError> {
    let trimmed = raw.trim();
    let base = trimmed.rsplit(['/', '\\']).next().unwrap_or("").trim();
    if base.is_empty() {
        return Err(PlatformError::invalid_args("附件名称不能为空"));
    }
    if base.chars().count() > 120 {
        return Err(PlatformError::invalid_args("附件名称不能超过 120 个字符"));
    }
    Ok(base.to_string())
}

fn sanitize_mime(raw: &str) -> Result<String, PlatformError> {
    let mime = raw.trim();
    if mime.is_empty() {
        return Ok("application/octet-stream".to_string());
    }
    if mime.len() > 100 || !mime.is_ascii() || mime.chars().any(|c| c.is_control() || c == ';') {
        return Err(PlatformError::invalid_args("附件 MIME 类型无效"));
    }
    let parsed: mime::Mime = mime
        .parse()
        .map_err(|_| PlatformError::invalid_args("附件 MIME 类型无效"))?;
    if parsed.type_() == mime::STAR || parsed.subtype() == mime::STAR {
        return Err(PlatformError::invalid_args("附件 MIME 类型无效"));
    }
    Ok(parsed.essence_str().to_string())
}

fn file_sha256(bytes: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(&Sha256::digest(bytes))
}

impl Application {
    pub fn attachments_list(&self, args: Value) -> Result<Value, PlatformError> {
        let input: ListInput = parse(args)?;
        let asset_id = parse_id(&input.asset_id, "资产")?;
        let exists = self
            .store
            .read(|conn| {
                let count: i64 = conn.query_row(
                    "SELECT count(*) FROM digital_assets WHERE id = ?1",
                    [asset_id],
                    |row| row.get(0),
                )?;
                Ok(count > 0)
            })
            .map_err(map_store)?;
        if !exists {
            return Err(PlatformError::not_found("资产"));
        }
        let items = self
            .store
            .read(|conn| {
                let mut stmt = conn.prepare(
                    "SELECT id, asset_id, name, mime, size, sha256, created_at
                     FROM asset_attachments WHERE asset_id = ?1 ORDER BY id DESC",
                )?;
                let rows = stmt.query_map([asset_id], row_to_meta)?;
                let items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
                Ok(items)
            })
            .map_err(map_store)?;
        Ok(json!({
            "total": items.len(),
            "items": items,
        }))
    }

    pub fn attachments_create(&self, args: Value) -> Result<Value, PlatformError> {
        let input: CreateInput = parse(args)?;
        let asset_id = parse_id(&input.asset_id, "资产")?;
        let name = sanitize_name(&input.name)?;
        let mime = sanitize_mime(&input.mime)?;
        let payload = input.content_base64.trim();
        let payload = payload
            .split_once(',')
            .map(|(_, body)| body)
            .unwrap_or(payload)
            .trim();
        if payload.is_empty() {
            return Err(PlatformError::invalid_args("附件内容不能为空"));
        }
        let bytes = STANDARD
            .decode(payload)
            .map_err(|_| PlatformError::invalid_args("附件内容不是有效的 Base64"))?;
        if bytes.is_empty() {
            return Err(PlatformError::invalid_args("附件内容不能为空"));
        }
        if bytes.len() > MAX_ATTACHMENT_BYTES {
            return Err(PlatformError::invalid_args(format!(
                "单个附件不能超过 2 MB（当前 {} 字节）",
                bytes.len()
            )));
        }
        let exists = self
            .store
            .read(|conn| {
                let count: i64 = conn.query_row(
                    "SELECT count(*) FROM digital_assets WHERE id = ?1",
                    [asset_id],
                    |row| row.get(0),
                )?;
                Ok(count > 0)
            })
            .map_err(map_store)?;
        if !exists {
            return Err(PlatformError::not_found("资产"));
        }
        let current: i64 = self
            .store
            .read(|conn| {
                conn.query_row(
                    "SELECT count(*) FROM asset_attachments WHERE asset_id = ?1",
                    [asset_id],
                    |row| row.get(0),
                )
            })
            .map_err(map_store)?;
        if current >= MAX_ATTACHMENTS_PER_ASSET {
            return Err(PlatformError::new(
                "CAPACITY",
                format!("每项资产最多保存 {MAX_ATTACHMENTS_PER_ASSET} 份凭证附件"),
            ));
        }
        let key = self.config_key()?.ok_or_else(|| {
            PlatformError::new(
                "CONFIG_KEY_MISSING",
                "附件加密密钥未配置；请设置保险库或 DIGILEGACY_DB_KEY_FILE / DIGILEGACY_CONFIG_KEY_FILE",
            )
        })?;
        let plain = STANDARD.encode(&bytes);
        let content_enc = encrypt_field_v2(&plain, &key)
            .map_err(|error| PlatformError::new("INTERNAL", format!("加密附件失败: {error}")))?;
        let sha256 = file_sha256(&bytes);
        let size = bytes.len() as i64;
        let created_at = Utc::now().to_rfc3339();
        let meta = self
            .store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO asset_attachments (asset_id, name, mime, size, sha256, content_enc, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    rusqlite::params![asset_id, name, mime, size, sha256, content_enc, created_at],
                )?;
                let id = conn.last_insert_rowid();
                Ok(AttachmentMeta {
                    id: id.to_string(),
                    asset_id: asset_id.to_string(),
                    name,
                    mime,
                    size,
                    sha256,
                    created_at,
                })
            })
            .map_err(map_store)?;
        self.audit(
            "asset.attachment.create",
            &format!("id={};asset={asset_id};bytes={size}", meta.id),
        )?;
        Ok(json!(meta))
    }

    pub fn attachments_get(&self, args: Value) -> Result<Value, PlatformError> {
        let input: IdInput = parse(args)?;
        let id = parse_id(&input.id, "附件")?;
        let row = self
            .store
            .read(|conn| {
                let found = conn
                    .query_row(
                        "SELECT id, asset_id, name, mime, size, sha256, created_at, content_enc
                         FROM asset_attachments WHERE id = ?1",
                        [id],
                        |row| {
                            let meta = row_to_meta(row)?;
                            let content_enc: String = row.get("content_enc")?;
                            Ok((meta, content_enc))
                        },
                    )
                    .optional()?;
                Ok(found)
            })
            .map_err(map_store)?;
        let Some((meta, content_enc)) = row else {
            return Err(PlatformError::not_found("附件"));
        };
        let key = self.config_key()?.ok_or_else(|| {
            PlatformError::new(
                "CONFIG_KEY_MISSING",
                "附件加密密钥未配置；请设置保险库或 DIGILEGACY_DB_KEY_FILE / DIGILEGACY_CONFIG_KEY_FILE",
            )
        })?;
        let content_base64 = decrypt_field_any(&content_enc, &key)
            .map_err(|error| PlatformError::new("INTERNAL", format!("解密附件失败: {error}")))?;
        self.audit(
            "asset.attachment.download",
            &format!("id={};asset={}", meta.id, meta.asset_id),
        )?;
        Ok(json!({
            "id": meta.id,
            "assetId": meta.asset_id,
            "name": meta.name,
            "mime": meta.mime,
            "size": meta.size,
            "sha256": meta.sha256,
            "createdAt": meta.created_at,
            "contentBase64": content_base64,
        }))
    }

    pub fn attachments_delete(&self, args: Value) -> Result<Value, PlatformError> {
        let input: IdInput = parse(args)?;
        let id = parse_id(&input.id, "附件")?;
        let asset_id = self
            .store
            .read(|conn| {
                let found = conn
                    .query_row(
                        "SELECT asset_id FROM asset_attachments WHERE id = ?1",
                        [id],
                        |row| row.get::<_, i64>("asset_id"),
                    )
                    .optional()?;
                Ok(found)
            })
            .map_err(map_store)?;
        let Some(asset_id) = asset_id else {
            return Err(PlatformError::not_found("附件"));
        };
        self.store
            .write(|conn| {
                conn.execute("DELETE FROM asset_attachments WHERE id = ?1", [id])?;
                Ok(())
            })
            .map_err(map_store)?;
        self.audit(
            "asset.attachment.delete",
            &format!("id={id};asset={asset_id}"),
        )?;
        Ok(json!({
            "id": id.to_string(),
            "assetId": asset_id.to_string(),
            "deleted": true,
        }))
    }
}
