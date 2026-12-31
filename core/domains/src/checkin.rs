//! 邮件签到链接：一次性令牌 + 两步确认（对标 lastsignal 的 checkin token）。
//!
//! 令牌只把 SHA-256 摘要存进 `app_settings`（`checkin.token`），明文只出现在
//! 提醒邮件里。每次发提醒都会轮换令牌，旧链接随即失效；任何一次成功签到
//! （控制台或邮件链接）都会清掉当前令牌。打开页面（GET）不改任何状态，只有
//! 提交表单（POST）才算完成签到，邮件安全扫描器的预取不会误触发签到。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::handoff::{generate_token, hash_token, public_base_url, valid_token};

pub const TOKEN_KEY: &str = "checkin.token";
pub const CHECKIN_PREFIX: &str = "/checkin/";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckinToken {
    pub digest: String,
    pub issued_at: String,
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right.iter())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// 生成并保存一枚新的签到令牌，返回明文（只应放进邮件正文）。
pub fn issue_token(conn: &Connection, at: &str) -> rusqlite::Result<String> {
    let raw = generate_token();
    let value = serde_json::to_string(&CheckinToken {
        digest: hash_token(&raw),
        issued_at: at.to_string(),
    })
    .unwrap_or_default();
    conn.execute(
        "INSERT INTO app_settings (key,value,updated_at) VALUES (?1,?2,?3)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
        params![TOKEN_KEY, value, at],
    )?;
    Ok(raw)
}

fn stored(conn: &Connection) -> rusqlite::Result<Option<CheckinToken>> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key=?1",
            [TOKEN_KEY],
            |row| row.get(0),
        )
        .optional()?;
    Ok(value.and_then(|raw| serde_json::from_str::<CheckinToken>(&raw).ok()))
}

/// 当前是否有可用的签到令牌（只做存在性判断，不暴露摘要）。
pub fn token_active(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(stored(conn)?.is_some())
}

pub fn verify_token(conn: &Connection, token: &str) -> rusqlite::Result<bool> {
    let token = token.trim();
    if !valid_token(token) {
        return Ok(false);
    }
    let Some(current) = stored(conn)? else {
        return Ok(false);
    };
    Ok(constant_time_eq(
        hash_token(token).as_bytes(),
        current.digest.as_bytes(),
    ))
}

/// 清掉当前令牌（签到成功或重新配置触发链时调用）。
pub fn clear_token(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM app_settings WHERE key=?1", [TOKEN_KEY])?;
    Ok(())
}

/// 把令牌拼成公开签到地址；未配置 `DIGILEGACY_PUBLIC_URL` 时只返回路径。
pub fn checkin_url(base: &str, token: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    if base.is_empty() {
        format!("{CHECKIN_PREFIX}{token}")
    } else {
        format!("{base}{CHECKIN_PREFIX}{token}")
    }
}

pub fn public_url(token: &str) -> String {
    checkin_url(&public_base_url(), token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use digilegacy_store::Store;

    fn open_store() -> Store {
        Store::open_in_memory(None).unwrap()
    }

    #[test]
    fn token_roundtrip_and_rotation() {
        let store = open_store();
        store
            .write(|conn| {
                let first = issue_token(conn, "2026-01-01T00:00:00+00:00")?;
                assert!(verify_token(conn, &first)?);
                assert!(!verify_token(conn, "not-a-token")?);
                let second = issue_token(conn, "2026-01-02T00:00:00+00:00")?;
                assert!(!verify_token(conn, &first)?, "旧令牌在轮换后失效");
                assert!(verify_token(conn, &second)?);
                clear_token(conn)?;
                assert!(!verify_token(conn, &second)?);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn checkin_url_handles_base() {
        assert_eq!(checkin_url("", "abc"), "/checkin/abc");
        assert_eq!(
            checkin_url("https://dl.example.com/", "abc"),
            "https://dl.example.com/checkin/abc"
        );
    }
}
