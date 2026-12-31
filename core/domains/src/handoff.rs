//! DOM-08 family handoff: a read-only bearer link issued at the final trigger stage.
//!
//! The token is 256 bits of OS randomness encoded as base64url (43 chars). Only its
//! SHA-256 hex digest is persisted; the plaintext appears once in the final
//! notification body and is never returned by any read command. The link stays
//! closed (409) until the trigger chain reaches stage 4, and a check-in or an
//! explicit revoke closes it permanently.

use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use digilegacy_store::Store;

use crate::assets::DomainError;

pub const HANDOFF_PREFIX: &str = "/family/";
pub const TOKEN_BYTES: usize = 32;
pub const TOKEN_LEN: usize = 43;
/// A freshly issued link stays valid for 90 days if nobody opens it.
pub const FIRST_OPEN_WINDOW_DAYS: i64 = 90;
/// Once the family has opened the page, it expires after 30 days without another visit.
pub const ACTIVE_WINDOW_DAYS: i64 = 30;
/// Optional second-step passcode for family links, stored in `app_settings`
/// as a salted SHA-256 digest. It is a soft gate against casual link
/// forwarding, not a replacement for platform identity checks.
pub const PASSCODE_KEY: &str = "handoff.passcode";
pub const PASSCODE_MIN_LEN: usize = 6;
pub const PASSCODE_MAX_LEN: usize = 12;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HandoffLink {
    pub id: i64,
    pub trigger_event_id: i64,
    pub created_at: String,
    pub last_used_at: String,
    pub expires_at: String,
    pub use_count: i64,
    pub revoked_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HandoffView {
    pub released: bool,
    pub trigger_enabled: bool,
    pub heirs_with_email: i64,
    pub passcode_enabled: bool,
    pub links: Vec<HandoffLink>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub id: i64,
    pub use_count: i64,
    pub created_at: String,
}

pub fn generate_token() -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    let mut bytes = [0u8; TOKEN_BYTES];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn hash_token(token: &str) -> String {
    data_encoding::HEXLOWER.encode(&Sha256::digest(token.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(bytes)
}

fn passcode_hash(salt: &str, code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(code.as_bytes());
    hex(&hasher.finalize())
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

/// Whether the owner has set a family access passcode.
pub fn passcode_enabled(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM app_settings WHERE key=?1",
            [PASSCODE_KEY],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Set or clear (empty / None) the family access passcode. Returns whether a
/// passcode is now configured. The plaintext code is never stored or logged.
pub fn set_passcode(conn: &Connection, code: Option<&str>, at: &str) -> rusqlite::Result<bool> {
    match code.map(str::trim).filter(|value| !value.is_empty()) {
        Some(code) => {
            let mut raw = [0u8; 16];
            rand::rng().fill_bytes(&mut raw);
            let salt = hex(&raw);
            let value = serde_json::json!({
                "salt": salt,
                "hash": passcode_hash(&salt, code),
            })
            .to_string();
            conn.execute(
                "INSERT INTO app_settings (key,value,updated_at) VALUES (?1,?2,?3)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
                params![PASSCODE_KEY, value, at],
            )?;
            Ok(true)
        }
        None => {
            conn.execute("DELETE FROM app_settings WHERE key=?1", [PASSCODE_KEY])?;
            Ok(false)
        }
    }
}

/// Verify a submitted passcode against the stored salted digest. When no
/// passcode is configured this returns true so the caller can keep the
/// existing link-only behavior.
pub fn verify_passcode(conn: &Connection, code: &str) -> rusqlite::Result<bool> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key=?1",
            [PASSCODE_KEY],
            |row| row.get(0),
        )
        .optional()?;
    let Some(value) = value else {
        return Ok(true);
    };
    let parsed: serde_json::Value = serde_json::from_str(&value).unwrap_or(serde_json::Value::Null);
    let (Some(salt), Some(hash)) = (parsed["salt"].as_str(), parsed["hash"].as_str()) else {
        return Ok(false);
    };
    Ok(constant_time_eq(
        passcode_hash(salt, code.trim()).as_bytes(),
        hash.as_bytes(),
    ))
}

/// Passcode failure throttle (persisted). Each family link keeps its own
/// counter under `app_settings` key `handoff.passcode.guard.<linkId>` so the
/// block survives a server restart and cannot be bypassed by parallel
/// requests. Mirrors the reference services' persistent rate limiting:
/// 5 failures inside a 15-minute window block the link for 15 minutes; a
/// correct passcode clears the counter; changing or clearing the passcode
/// wipes every counter.
pub const THROTTLE_PREFIX: &str = "handoff.passcode.guard.";
pub const PASSCODE_MAX_FAILURES: u32 = 5;
pub const PASSCODE_WINDOW_SECS: i64 = 15 * 60;
pub const PASSCODE_BLOCK_SECS: i64 = 15 * 60;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ThrottleState {
    failures: u32,
    /// Unix seconds when the current counting window opened.
    window_start: i64,
    /// Unix seconds until which the link is blocked (0 = not blocked).
    blocked_until: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasscodeOutcome {
    /// Passcode matched; the counter for this link has been cleared.
    Ok,
    /// Passcode did not match. `blocked` is true when this failure tripped the block.
    Wrong { blocked: bool },
    /// Link is blocked; even the correct passcode is refused until the timer ends.
    Locked { retry_after_seconds: u64 },
}

fn throttle_key(link_id: i64) -> String {
    format!("{THROTTLE_PREFIX}{link_id}")
}

fn load_throttle(conn: &Connection, link_id: i64) -> rusqlite::Result<ThrottleState> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key=?1",
            [throttle_key(link_id)],
            |row| row.get(0),
        )
        .optional()?;
    Ok(value
        .and_then(|raw| serde_json::from_str::<ThrottleState>(&raw).ok())
        .unwrap_or_default())
}

fn save_throttle(
    conn: &Connection,
    link_id: i64,
    state: &ThrottleState,
    now_s: i64,
) -> rusqlite::Result<()> {
    let value = serde_json::to_string(state).unwrap_or_default();
    conn.execute(
        "INSERT INTO app_settings (key,value,updated_at) VALUES (?1,?2,?3)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
        params![throttle_key(link_id), value, now_s.to_string()],
    )?;
    Ok(())
}

/// Remove every link's throttle state (called when the passcode changes).
pub fn clear_passcode_throttle(conn: &Connection) -> rusqlite::Result<usize> {
    conn.execute(
        "DELETE FROM app_settings WHERE key LIKE ?1",
        [format!("{THROTTLE_PREFIX}%")],
    )
}

/// Check the block, verify the passcode and update the counter inside one
/// transaction so concurrent guesses cannot slip past the limit.
pub fn attempt_passcode(
    conn: &mut Connection,
    link_id: i64,
    code: &str,
    now: DateTime<Utc>,
) -> rusqlite::Result<PasscodeOutcome> {
    let now_s = now.timestamp();
    let tx = conn.transaction()?;
    let mut state = load_throttle(&tx, link_id)?;
    if state.blocked_until > now_s {
        return Ok(PasscodeOutcome::Locked {
            retry_after_seconds: (state.blocked_until - now_s) as u64,
        });
    }
    if state.blocked_until != 0 {
        // The block just ran out: start counting from scratch.
        state = ThrottleState {
            failures: 0,
            window_start: now_s,
            blocked_until: 0,
        };
    }
    if state.window_start == 0 || now_s - state.window_start > PASSCODE_WINDOW_SECS {
        state.failures = 0;
        state.window_start = now_s;
    }
    if verify_passcode(&tx, code)? {
        tx.execute(
            "DELETE FROM app_settings WHERE key=?1",
            [throttle_key(link_id)],
        )?;
        tx.commit()?;
        return Ok(PasscodeOutcome::Ok);
    }
    state.failures += 1;
    let blocked = state.failures >= PASSCODE_MAX_FAILURES;
    if blocked {
        state.blocked_until = now_s + PASSCODE_BLOCK_SECS;
        state.failures = 0;
    }
    save_throttle(&tx, link_id, &state, now_s)?;
    tx.commit()?;
    Ok(PasscodeOutcome::Wrong { blocked })
}

pub fn valid_token(token: &str) -> bool {
    token.len() == TOKEN_LEN
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Public origin configured for the deployment, without a trailing slash.
pub fn public_base_url() -> String {
    std::env::var("DIGILEGACY_PUBLIC_URL")
        .unwrap_or_default()
        .trim()
        .trim_end_matches('/')
        .to_string()
}

pub fn family_url(base: &str, token: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    if base.is_empty() {
        format!("{HANDOFF_PREFIX}{token}")
    } else {
        format!("{base}{HANDOFF_PREFIX}{token}")
    }
}

/// Issue one link per final trigger event. Called inside the stage-4 transaction;
/// re-evaluating the same event returns `None` so the plaintext token is never
/// regenerated or leaked twice.
pub fn issue_for_event(
    conn: &Connection,
    at: &str,
    event_id: i64,
) -> rusqlite::Result<Option<String>> {
    let existing: i64 = conn.query_row(
        "SELECT count(*) FROM handoff_links WHERE trigger_event_id=?1",
        [event_id],
        |row| row.get(0),
    )?;
    if existing > 0 {
        return Ok(None);
    }
    let token = generate_token();
    conn.execute(
        "INSERT INTO handoff_links (token_hash, trigger_event_id, created_at) VALUES (?1,?2,?3)",
        params![hash_token(&token), event_id, at],
    )?;
    Ok(Some(token))
}

fn parse_time(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|at| at.with_timezone(&Utc))
}

/// Links are not bearer-forever: a new link has a 90-day first-open window,
/// and after the first visit it expires 30 days after the most recent visit.
/// `record_access` refreshes `last_used_at` on every successful open, which
/// slides the active window forward without a schema change.
pub fn expires_at(created_at: &str, last_used_at: &str) -> Option<DateTime<Utc>> {
    let created = parse_time(created_at)?;
    match parse_time(last_used_at).filter(|used| *used >= created) {
        Some(used) => Some(used + Duration::days(ACTIVE_WINDOW_DAYS)),
        None => Some(created + Duration::days(FIRST_OPEN_WINDOW_DAYS)),
    }
}

fn link_rows(conn: &Connection) -> rusqlite::Result<Vec<HandoffLink>> {
    let mut stmt = conn.prepare(
        "SELECT id, trigger_event_id, created_at, coalesce(last_used_at,''),
                use_count, coalesce(revoked_at,'')
         FROM handoff_links ORDER BY id DESC LIMIT 10",
    )?;
    let rows = stmt.query_map([], |row| {
        let created_at: String = row.get(2)?;
        let last_used_at: String = row.get(3)?;
        Ok(HandoffLink {
            id: row.get(0)?,
            trigger_event_id: row.get(1)?,
            expires_at: expires_at(&created_at, &last_used_at)
                .map(|at| at.to_rfc3339())
                .unwrap_or_default(),
            created_at,
            last_used_at,
            use_count: row.get(4)?,
            revoked_at: row.get(5)?,
        })
    })?;
    rows.collect()
}

pub fn status(store: &Store) -> Result<HandoffView, DomainError> {
    store
        .read(|conn| {
            let (enabled, stage): (i64, i64) = conn
                .query_row(
                    "SELECT coalesce(enabled,0), coalesce(trigger_stage,0) FROM dms_config WHERE id=1",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?
                .unwrap_or((0, 0));
            let heirs_with_email: i64 = conn.query_row(
                "SELECT count(*) FROM heirs WHERE trim(coalesce(email,'')) != ''",
                [],
                |row| row.get(0),
            )?;
            Ok(HandoffView {
                released: stage >= 4,
                trigger_enabled: enabled > 0,
                heirs_with_email,
                passcode_enabled: passcode_enabled(conn)?,
                links: link_rows(conn)?,
            })
        })
        .map_err(DomainError::from)
}

pub fn resolve(store: &Store, token: &str) -> Result<Resolved, DomainError> {
    let invalid = || DomainError::NotFound("领取链接无效或已撤销".to_string());
    if !valid_token(token) {
        return Err(invalid());
    }
    let hash = hash_token(token);
    let row = store
        .read(|conn| {
            let link = conn
                .query_row(
                    "SELECT id, created_at, use_count, coalesce(revoked_at,'')
                     FROM handoff_links WHERE token_hash=?1",
                    [&hash],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, String>(3)?,
                        ))
                    },
                )
                .optional()?;
            let stage: i64 = conn
                .query_row(
                    "SELECT coalesce(trigger_stage,0) FROM dms_config WHERE id=1",
                    [],
                    |row| row.get(0),
                )
                .optional()?
                .unwrap_or(0);
            Ok((link, stage))
        })
        .map_err(DomainError::from)?;
    let (link, stage) = row;
    let Some((id, created_at, use_count, revoked_at)) = link else {
        return Err(invalid());
    };
    if !revoked_at.is_empty() {
        return Err(invalid());
    }
    if stage < 4 {
        return Err(DomainError::Conflict(
            "触发链尚未进入最终交付阶段，领取页暂未开放".to_string(),
        ));
    }
    let last_used_at: String = store
        .read(|conn| {
            Ok(conn
                .query_row(
                    "SELECT coalesce(last_used_at,'') FROM handoff_links WHERE id=?1",
                    [id],
                    |row| row.get(0),
                )
                .optional()?
                .unwrap_or_default())
        })
        .map_err(DomainError::from)?;
    if let Some(expires) = expires_at(&created_at, &last_used_at) {
        if Utc::now() > expires {
            let detail = if last_used_at.is_empty() {
                format!("自创建起超过 {FIRST_OPEN_WINDOW_DAYS} 天未打开")
            } else {
                format!("超过 {ACTIVE_WINDOW_DAYS} 天未访问")
            };
            return Err(DomainError::NotFound(format!(
                "领取链接已过期（{detail}）。请联系持有人重新确认或由其他家人转达最新链接。"
            )));
        }
    }
    Ok(Resolved {
        id,
        use_count,
        created_at,
    })
}

pub fn record_access(store: &Store, id: i64, at: &str) -> Result<i64, DomainError> {
    store
        .write(|conn| {
            conn.execute(
                "UPDATE handoff_links SET use_count = use_count + 1, last_used_at=?1 WHERE id=?2",
                params![at, id],
            )?;
            let count: i64 = conn.query_row(
                "SELECT use_count FROM handoff_links WHERE id=?1",
                [id],
                |row| row.get(0),
            )?;
            Ok(count)
        })
        .map_err(DomainError::from)
}

pub fn revoke_all(store: &Store, at: &str) -> Result<usize, DomainError> {
    store
        .write(|conn| {
            let changed = conn.execute(
                "UPDATE handoff_links SET revoked_at=?1 WHERE coalesce(revoked_at,'') = ''",
                [at],
            )?;
            Ok(changed)
        })
        .map_err(DomainError::from)
}

/// Revoke all links inside an existing transaction (used by check-in, which
/// proves the holder is still alive).
pub fn revoke_all_in(conn: &Connection, at: &str) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE handoff_links SET revoked_at=?1 WHERE coalesce(revoked_at,'') = ''",
        [at],
    )
}

pub fn now() -> String {
    Utc::now().to_rfc3339()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open_in_memory(None).unwrap()
    }

    fn set_stage(store: &Store, enabled: i64, stage: i64) {
        store
            .write(|conn| {
                conn.execute(
                    "UPDATE dms_config SET enabled=?1, trigger_stage=?2 WHERE id=1",
                    params![enabled, stage],
                )?;
                Ok(())
            })
            .unwrap();
    }

    fn issue(store: &Store, event_id: i64) -> String {
        store
            .write(|conn| {
                let token = issue_for_event(conn, "2026-12-25T10:00:00+08:00", event_id)?;
                Ok(token.unwrap_or_default())
            })
            .unwrap()
    }

    #[test]
    fn token_is_256_bit_urlsafe_and_only_its_hash_is_stored() {
        let token = generate_token();
        assert!(valid_token(&token));
        assert_eq!(token.len(), TOKEN_LEN);
        assert!(!valid_token("short"));
        assert!(!valid_token(&format!("{token}!{}", "x".repeat(10))));
        let hash = hash_token(&token);
        assert_eq!(hash.len(), 64);
        assert_ne!(hash, token);

        let store = store();
        set_stage(&store, 1, 4);
        let issued = issue(&store, 7);
        assert!(valid_token(&issued));
        let stored: String = store
            .read(|conn| conn.query_row("SELECT token_hash FROM handoff_links", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(stored, hash_token(&issued));
        assert!(!stored.contains(&issued));
    }

    #[test]
    fn issuing_twice_for_the_same_event_returns_none() {
        let store = store();
        let first = store
            .write(|conn| {
                Ok(issue_for_event(conn, "2026-12-25T10:00:00+08:00", 9)?.unwrap_or_default())
            })
            .unwrap();
        assert_eq!(first.len(), TOKEN_LEN);
        let second = store
            .write(|conn| Ok(issue_for_event(conn, "2026-12-25T10:00:00+08:00", 9)?))
            .unwrap();
        assert!(second.is_none());
        let count: i64 = store
            .read(|conn| conn.query_row("SELECT count(*) FROM handoff_links", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn link_is_closed_until_stage_four_then_resolves() {
        let store = store();
        let token = issue(&store, 1);
        set_stage(&store, 1, 3);
        let err = resolve(&store, &token).unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));
        set_stage(&store, 1, 4);
        let resolved = resolve(&store, &token).unwrap();
        assert_eq!(resolved.use_count, 0);
    }

    #[test]
    fn unknown_malformed_and_revoked_links_look_the_same() {
        let store = store();
        set_stage(&store, 1, 4);
        let token = issue(&store, 2);
        assert!(matches!(
            resolve(&store, "not-a-token").unwrap_err(),
            DomainError::NotFound(_)
        ));
        assert!(matches!(
            resolve(&store, &generate_token()).unwrap_err(),
            DomainError::NotFound(_)
        ));
        let revoked = revoke_all(&store, "2026-12-25T11:00:00+08:00").unwrap();
        assert_eq!(revoked, 1);
        let err = resolve(&store, &token).unwrap_err();
        match err {
            DomainError::NotFound(message) => {
                assert!(message.contains("无效或已撤销"));
            }
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[test]
    fn access_is_counted_and_status_reports_readiness() {
        let store = store();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO heirs (name, email, is_executor, created_at, updated_at)
                     VALUES ('林若岚', 'heir@example.com', 1, 'now', 'now')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO heirs (name, email, is_executor, created_at, updated_at)
                     VALUES ('无邮箱继承人', '', 0, 'now', 'now')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let before = status(&store).unwrap();
        assert!(!before.released);
        assert!(!before.trigger_enabled);
        assert_eq!(before.heirs_with_email, 1);
        assert!(before.links.is_empty());

        set_stage(&store, 1, 4);
        let token = issue(&store, 3);
        let resolved = resolve(&store, &token).unwrap();
        let first = record_access(&store, resolved.id, "2026-12-25T12:00:00+08:00").unwrap();
        let second = record_access(&store, resolved.id, "2026-12-25T12:05:00+08:00").unwrap();
        assert_eq!((first, second), (1, 2));

        let after = status(&store).unwrap();
        assert!(after.released);
        assert!(after.trigger_enabled);
        assert_eq!(after.links.len(), 1);
        assert_eq!(after.links[0].use_count, 2);
        assert_eq!(after.links[0].last_used_at, "2026-12-25T12:05:00+08:00");
    }

    #[test]
    fn link_expiry_uses_90_day_first_window_and_30_day_active_window() {
        let created = "2026-12-25T10:00:00+08:00";
        let fresh = expires_at(created, "").unwrap();
        assert_eq!(fresh, parse_time(created).unwrap() + Duration::days(90));
        let used = "2026-12-26T10:00:00+08:00";
        let active = expires_at(created, used).unwrap();
        assert_eq!(active, parse_time(used).unwrap() + Duration::days(30));
        assert_eq!(expires_at("not-a-date", ""), None);
    }

    #[test]
    fn expired_links_are_rejected_and_recent_access_keeps_them_open() {
        let store = store();
        set_stage(&store, 1, 4);
        let token = "e".repeat(TOKEN_LEN);
        let now = Utc::now();
        let old_created = (now - Duration::days(120)).to_rfc3339();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO handoff_links (token_hash, trigger_event_id, created_at) VALUES (?1, 5, ?2)",
                    params![hash_token(&token), old_created],
                )?;
                Ok(())
            })
            .unwrap();
        let expired = resolve(&store, &token).unwrap_err();
        assert!(matches!(expired, DomainError::NotFound(message) if message.contains("过期")));

        // An opened link follows the 30-day active window: 50 days old but last
        // opened 40 days ago must be refused even though the first window (90 days) has not ended.
        let created_50 = (now - Duration::days(50)).to_rfc3339();
        let opened_40 = (now - Duration::days(40)).to_rfc3339();
        store
            .write(|conn| {
                conn.execute(
                    "UPDATE handoff_links SET created_at=?1, last_used_at=?2, use_count=1 WHERE token_hash=?3",
                    params![created_50, opened_40, hash_token(&token)],
                )?;
                Ok(())
            })
            .unwrap();
        let stale = resolve(&store, &token).unwrap_err();
        assert!(matches!(stale, DomainError::NotFound(message) if message.contains("过期")));

        let recent = (now - Duration::days(2)).to_rfc3339();
        store
            .write(|conn| {
                conn.execute(
                    "UPDATE handoff_links SET last_used_at=?1 WHERE token_hash=?2",
                    params![recent, hash_token(&token)],
                )?;
                Ok(())
            })
            .unwrap();
        assert!(resolve(&store, &token).is_ok());
        let after = status(&store).unwrap();
        assert!(!after.links[0].expires_at.is_empty());
    }

    #[test]
    fn family_url_handles_empty_and_trailing_slash_base() {
        let token = "a".repeat(TOKEN_LEN);
        assert_eq!(family_url("", &token), format!("/family/{token}"));
        assert_eq!(
            family_url("https://legacy.example.com/", &token),
            format!("https://legacy.example.com/family/{token}")
        );
    }

    #[test]
    fn passcode_is_salted_hashed_and_verifiable() {
        let store = store();
        let set = store
            .write(|conn| {
                Ok(set_passcode(
                    conn,
                    Some("246810"),
                    "2026-12-27T09:00:00+08:00",
                )?)
            })
            .unwrap();
        assert!(set);
        let stored: String = store
            .read(|conn| {
                conn.query_row(
                    "SELECT value FROM app_settings WHERE key=?1",
                    [PASSCODE_KEY],
                    |row| row.get(0),
                )
            })
            .unwrap();
        assert!(!stored.contains("246810"));
        assert!(store.read(|conn| verify_passcode(conn, "246810")).unwrap());
        assert!(!store.read(|conn| verify_passcode(conn, "000000")).unwrap());
        assert!(store.read(passcode_enabled).unwrap());
        let cleared = store
            .write(|conn| {
                Ok(set_passcode(
                    conn,
                    Some("   "),
                    "2026-12-27T09:01:00+08:00",
                )?)
            })
            .unwrap();
        assert!(!cleared);
        assert!(!store.read(passcode_enabled).unwrap());
        assert!(store.read(|conn| verify_passcode(conn, "wrong")).unwrap());
    }

    fn attempt(store: &Store, link_id: i64, code: &str, at: DateTime<Utc>) -> PasscodeOutcome {
        store
            .write(|conn| Ok(attempt_passcode(conn, link_id, code, at)?))
            .unwrap()
    }

    #[test]
    fn passcode_throttle_blocks_fifth_failure_and_ignores_correct_code_while_locked() {
        let store = store();
        store
            .write(|conn| Ok(set_passcode(conn, Some("246810"), "now")?))
            .unwrap();
        let t0 = parse_time("2026-12-27T09:00:00+00:00").unwrap();
        for _ in 0..4 {
            assert_eq!(
                attempt(&store, 7, "000000", t0 + Duration::seconds(1)),
                PasscodeOutcome::Wrong { blocked: false }
            );
        }
        assert_eq!(
            attempt(&store, 7, "000000", t0 + Duration::seconds(2)),
            PasscodeOutcome::Wrong { blocked: true }
        );
        // Even the right passcode is refused while the block is active.
        match attempt(&store, 7, "246810", t0 + Duration::seconds(3)) {
            PasscodeOutcome::Locked {
                retry_after_seconds,
            } => {
                assert!(retry_after_seconds > 0);
                assert!(retry_after_seconds <= PASSCODE_BLOCK_SECS as u64);
            }
            other => panic!("expected Locked, got {other:?}"),
        }
        // Another link is not affected by link 7's block.
        assert_eq!(
            attempt(&store, 8, "246810", t0 + Duration::seconds(3)),
            PasscodeOutcome::Ok
        );
        // Once the block expires the correct passcode is accepted and clears the state.
        let after_block = t0 + Duration::seconds(2 + PASSCODE_BLOCK_SECS + 1);
        assert_eq!(
            attempt(&store, 7, "246810", after_block),
            PasscodeOutcome::Ok
        );
        assert_eq!(
            store
                .read(|conn| load_throttle(conn, 7).map(|s| s.failures))
                .unwrap(),
            0
        );
    }

    #[test]
    fn passcode_throttle_state_lives_in_app_settings_and_window_expires() {
        let store = store();
        store
            .write(|conn| Ok(set_passcode(conn, Some("246810"), "now")?))
            .unwrap();
        let t0 = parse_time("2026-12-27T09:00:00+00:00").unwrap();
        for _ in 0..3 {
            attempt(&store, 3, "000000", t0);
        }
        let raw: String = store
            .read(|conn| {
                conn.query_row(
                    "SELECT value FROM app_settings WHERE key=?1",
                    [format!("{THROTTLE_PREFIX}3")],
                    |row| row.get(0),
                )
            })
            .unwrap();
        assert!(raw.contains("\"failures\":3"));
        assert!(!raw.contains("246810"));

        // 15 minutes later the window restarts, so 3 more failures do not block yet.
        let later = t0 + Duration::seconds(PASSCODE_WINDOW_SECS + 1);
        for _ in 0..3 {
            assert_eq!(
                attempt(&store, 3, "000000", later),
                PasscodeOutcome::Wrong { blocked: false }
            );
        }

        // Changing the passcode wipes every counter.
        store
            .write(|conn| {
                set_passcode(conn, Some("135790"), "now")?;
                clear_passcode_throttle(conn)?;
                Ok(())
            })
            .unwrap();
        let remaining: i64 = store
            .read(|conn| {
                conn.query_row(
                    "SELECT count(*) FROM app_settings WHERE key LIKE ?1",
                    [format!("{THROTTLE_PREFIX}%")],
                    |row| row.get(0),
                )
            })
            .unwrap();
        assert_eq!(remaining, 0);
        assert_eq!(attempt(&store, 3, "135790", later), PasscodeOutcome::Ok);
    }
}
