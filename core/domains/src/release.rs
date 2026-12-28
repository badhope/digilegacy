//! Trusted release gate: a missed check-in does not instantly expose family
//! links. When configured, named verifiers must confirm (quorum) and a cooling
//! window must pass before the trigger reaches stage 4.
//!
//! State lives in `app_settings` (`release.policy`) so the schema and existing
//! single-user vault stay unchanged. Verifier links are capability tokens that
//! only open a confirmation form — they never reveal assets or heirs.

use chrono::{Duration, Utc};
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use digilegacy_store::Store;

use crate::assets::DomainError;
use crate::handoff;
use crate::notify;

pub const RELEASE_KEY: &str = "release.policy";
pub const MAX_VERIFIERS: usize = 3;
pub const MAX_COOLING_HOURS: i64 = 168;
pub const MAX_NAME: usize = 80;
pub const MAX_CONTACT: usize = 160;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verifier {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub relation: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    /// Capability token for the zero-script `/verify/<token>` form. It grants
    /// no read access to assets; it only lets a named verifier confirm/decline.
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub confirmed_at: String,
    #[serde(default)]
    pub declined_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    pub enabled: bool,
    pub quorum: i64,
    pub cooling_hours: i64,
    pub verifiers: Vec<Verifier>,
    pub state: String,
    pub awaiting_at: String,
    pub ready_at: String,
    pub release_at: String,
    pub released_at: String,
    pub updated_at: String,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            enabled: false,
            quorum: 1,
            cooling_hours: 72,
            verifiers: Vec::new(),
            state: "idle".to_string(),
            awaiting_at: String::new(),
            ready_at: String::new(),
            release_at: String::new(),
            released_at: String::new(),
            updated_at: String::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifierInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub relation: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureInput {
    pub enabled: bool,
    pub quorum: i64,
    pub cooling_hours: i64,
    #[serde(default)]
    pub verifiers: Vec<VerifierInput>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage4Outcome {
    /// Trusted release is off: caller keeps the legacy immediate stage-4 path.
    Legacy,
    /// Waiting for verifiers or cooling window; family links stay closed.
    Waiting,
    /// Gate released the trigger inside this call (stage set to 4, final
    /// notifications queued, handoff link issued).
    ReleasedNow,
}

fn clean(value: &str, max: usize, field: &str) -> Result<String, DomainError> {
    let trimmed = value.trim();
    if trimmed.chars().count() > max {
        return Err(DomainError::Invalid(format!(
            "{field}不能超过 {max} 个字符"
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(DomainError::Invalid(format!("{field}包含非法字符")));
    }
    Ok(trimmed.to_string())
}

fn clean_email(value: &str) -> Result<String, DomainError> {
    let email = value.trim();
    if email.is_empty() {
        return Ok(String::new());
    }
    if email.chars().count() > 254
        || email.chars().any(char::is_whitespace)
        || email.chars().any(char::is_control)
    {
        return Err(DomainError::Invalid("见证人邮箱格式不正确".to_string()));
    }
    let mut parts = email.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = parts.next().unwrap_or_default();
    if local.is_empty()
        || domain.is_empty()
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || parts.next().is_some()
    {
        return Err(DomainError::Invalid("见证人邮箱格式不正确".to_string()));
    }
    Ok(email.to_string())
}

fn new_verifier_id(index: usize) -> String {
    let mut raw = [0u8; 6];
    rand::rng().fill_bytes(&mut raw);
    let suffix: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    format!("v{}-{suffix}", index + 1)
}

fn parse_time(value: &str) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    value.parse().ok()
}

pub fn load_policy_in(conn: &Connection) -> rusqlite::Result<Policy> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key=?1",
            [RELEASE_KEY],
            |row| row.get(0),
        )
        .optional()?;
    let Some(raw) = raw else {
        return Ok(Policy::default());
    };
    Ok(serde_json::from_str(&raw).unwrap_or_default())
}

fn save_policy_in(conn: &Connection, policy: &Policy, at: &str) -> rusqlite::Result<()> {
    let value = serde_json::to_string(policy).unwrap_or_else(|_| "{}".to_string());
    conn.execute(
        "INSERT INTO app_settings (key,value,updated_at) VALUES (?1,?2,?3)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
        params![RELEASE_KEY, value, at],
    )?;
    Ok(())
}

fn stage_in(conn: &Connection) -> rusqlite::Result<i64> {
    Ok(conn
        .query_row(
            "SELECT coalesce(trigger_stage,0) FROM dms_config WHERE id=1",
            [],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

pub fn verify_url(base: &str, token: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    if base.is_empty() {
        format!("/verify/{token}")
    } else {
        format!("{base}/verify/{token}")
    }
}

/// Owner-facing read model: includes verifier capability paths so the holder
/// can copy/share a link when SMTP is not configured.
pub fn view(store: &Store) -> Result<serde_json::Value, DomainError> {
    store
        .read(|conn| {
            let policy = load_policy_in(conn)?;
            let stage = stage_in(conn)?;
            let base = handoff::public_base_url();
            let confirmed = policy
                .verifiers
                .iter()
                .filter(|v| !v.confirmed_at.is_empty())
                .count();
            let declined = policy
                .verifiers
                .iter()
                .filter(|v| !v.declined_at.is_empty())
                .count();
            let verifiers: Vec<serde_json::Value> = policy
                .verifiers
                .iter()
                .map(|v| {
                    serde_json::json!({
                        "id": v.id,
                        "name": v.name,
                        "relation": v.relation,
                        "email": v.email,
                        "phone": v.phone,
                        "verifyPath": format!("/verify/{}", v.token),
                        "verifyUrl": verify_url(&base, &v.token),
                        "confirmedAt": v.confirmed_at,
                        "declinedAt": v.declined_at,
                    })
                })
                .collect();
            Ok(serde_json::json!({
                "enabled": policy.enabled,
                "quorum": policy.quorum,
                "coolingHours": policy.cooling_hours,
                "state": policy.state,
                "awaitingAt": policy.awaiting_at,
                "readyAt": policy.ready_at,
                "releaseAt": policy.release_at,
                "releasedAt": policy.released_at,
                "updatedAt": policy.updated_at,
                "triggerStage": stage,
                "released": stage >= 4,
                "confirmedCount": confirmed,
                "declinedCount": declined,
                "verifierCount": policy.verifiers.len(),
                "verifiers": verifiers,
                "publicBaseUrl": base,
            }))
        })
        .map_err(DomainError::from)
}

pub fn configure(store: &Store, input: &ConfigureInput) -> Result<serde_json::Value, DomainError> {
    if !(1..=2).contains(&input.quorum) {
        return Err(DomainError::Invalid(
            "见证人确认门槛只能是 1 或 2 人".to_string(),
        ));
    }
    if !(0..=MAX_COOLING_HOURS).contains(&input.cooling_hours) {
        return Err(DomainError::Invalid(format!(
            "冷却期必须在 0..={MAX_COOLING_HOURS} 小时之间"
        )));
    }
    if input.verifiers.len() > MAX_VERIFIERS {
        return Err(DomainError::Invalid(format!(
            "见证人最多 {MAX_VERIFIERS} 位"
        )));
    }
    if input.enabled && input.verifiers.len() < input.quorum as usize {
        return Err(DomainError::Invalid(format!(
            "启用可信释放至少需要 {} 位见证人",
            input.quorum
        )));
    }
    let mut seen = std::collections::HashSet::new();
    let mut verifiers = Vec::with_capacity(input.verifiers.len());
    for (index, raw) in input.verifiers.iter().enumerate() {
        let name = clean(&raw.name, MAX_NAME, "见证人姓名")?;
        if name.is_empty() {
            return Err(DomainError::Invalid("见证人姓名不能为空".to_string()));
        }
        let relation = clean(
            raw.relation.as_deref().unwrap_or(""),
            MAX_NAME,
            "与持有人关系",
        )?;
        let email = clean_email(raw.email.as_deref().unwrap_or(""))?;
        let phone = clean(
            raw.phone.as_deref().unwrap_or(""),
            MAX_CONTACT,
            "见证人电话",
        )?;
        if email.is_empty() && phone.is_empty() {
            return Err(DomainError::Invalid(format!(
                "见证人「{name}」至少需要邮箱或电话用于通知"
            )));
        }
        let id = raw
            .id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| new_verifier_id(index));
        if !seen.insert(id.clone()) {
            return Err(DomainError::Invalid("见证人 ID 重复".to_string()));
        }
        verifiers.push(Verifier {
            id,
            name,
            relation,
            email,
            phone,
            // Any configuration change rotates confirmation tokens so old
            // links cannot silently confirm a different verifier setup.
            token: handoff::generate_token(),
            confirmed_at: String::new(),
            declined_at: String::new(),
        });
    }
    let now = Utc::now().to_rfc3339();
    store
        .write(|conn| {
            let tx = conn.transaction()?;
            let policy = Policy {
                enabled: input.enabled,
                quorum: input.quorum,
                cooling_hours: input.cooling_hours,
                verifiers,
                state: "idle".to_string(),
                awaiting_at: String::new(),
                ready_at: String::new(),
                release_at: String::new(),
                released_at: String::new(),
                updated_at: now.clone(),
            };
            save_policy_in(&tx, &policy, &now)?;
            tx.commit()?;
            Ok(())
        })
        .map_err(DomainError::from)?;
    view(store)
}

/// Called inside the trigger stage-4 transition when trusted release is on.
/// Returns `true` when the gate is active (caller must not release directly).
pub fn gate_stage4_in(conn: &Connection, at: &str) -> rusqlite::Result<Stage4Outcome> {
    let mut policy = load_policy_in(conn)?;
    if !policy.enabled || policy.verifiers.is_empty() {
        return Ok(Stage4Outcome::Legacy);
    }
    let now = parse_time(at).unwrap_or_else(|| Utc::now().fixed_offset());
    if policy.state == "released" {
        // Make sure the trigger row is consistent even after a crash/restart.
        conn.execute("UPDATE dms_config SET trigger_stage=4 WHERE id=1", [])?;
        return Ok(Stage4Outcome::ReleasedNow);
    }
    if policy.state == "cooldown" {
        let due = parse_time(&policy.release_at)
            .map(|t| now >= t)
            .unwrap_or(true);
        if due {
            release_now_in(conn, &now.to_rfc3339(), &mut policy)?;
            return Ok(Stage4Outcome::ReleasedNow);
        }
        return Ok(Stage4Outcome::Waiting);
    }
    if policy.state == "awaiting" || policy.state == "declined" {
        return Ok(Stage4Outcome::Waiting);
    }
    // idle → awaiting verifier confirmation
    policy.state = "awaiting".to_string();
    policy.awaiting_at = at.to_string();
    policy.ready_at.clear();
    policy.release_at.clear();
    policy.released_at.clear();
    policy.updated_at = at.to_string();
    for verifier in &mut policy.verifiers {
        verifier.confirmed_at.clear();
        verifier.declined_at.clear();
    }
    save_policy_in(conn, &policy, at)?;
    let detail = "签到超期且等待期结束：等待见证人确认（家人领取链接尚未释放）";
    conn.execute(
        "INSERT INTO trigger_events (created_at, kind, stage, detail) VALUES (?1,'release.awaiting',3,?2)",
        params![at, detail],
    )?;
    let event_id = conn.last_insert_rowid();
    notify::enqueue_verifiers(conn, at, event_id, &policy.verifiers)?;
    Ok(Stage4Outcome::Waiting)
}

fn release_now_in(conn: &Connection, at: &str, policy: &mut Policy) -> rusqlite::Result<()> {
    // Final event + outbox + handoff link issuance mirror the legacy stage-4 path.
    let detail = "见证人确认与冷却期结束，进入最终交付阶段";
    conn.execute(
        "INSERT INTO trigger_events (created_at, kind, stage, detail) VALUES (?1,'final',4,?2)",
        params![at, detail],
    )?;
    let event_id = conn.last_insert_rowid();
    notify::enqueue_final(conn, at, event_id)?;
    conn.execute("UPDATE dms_config SET trigger_stage=4 WHERE id=1", [])?;
    policy.state = "released".to_string();
    policy.released_at = at.to_string();
    policy.updated_at = at.to_string();
    save_policy_in(conn, policy, at)?;
    Ok(())
}

/// Public verifier decision. `decision` is `confirm` or `decline`.
pub fn decide(
    store: &Store,
    token: &str,
    decision: &str,
) -> Result<serde_json::Value, DomainError> {
    if token.is_empty() || token.len() > 128 || !handoff::valid_token(token) {
        return Err(DomainError::NotFound("见证人确认链接无效".to_string()));
    }
    if decision != "confirm" && decision != "decline" {
        return Err(DomainError::Invalid("确认操作无效".to_string()));
    }
    let now = Utc::now().to_rfc3339();
    let outcome = store
        .write(|conn| {
            let tx = conn.transaction()?;
            let mut policy = load_policy_in(&tx)?;
            let Some(index) = policy.verifiers.iter().position(|v| v.token == token) else {
                return Ok(Err(DomainError::NotFound("见证人确认链接无效".to_string())));
            };
            if decision == "confirm" {
                if policy.state != "awaiting" && policy.state != "cooldown" {
                    return Ok(Err(DomainError::Conflict(
                        "当前不在等待见证人确认的阶段，无法确认".to_string(),
                    )));
                }
                if policy.verifiers[index].declined_at.is_empty() {
                    policy.verifiers[index].confirmed_at = now.clone();
                }
                let confirmed = policy
                    .verifiers
                    .iter()
                    .filter(|v| !v.confirmed_at.is_empty())
                    .count() as i64;
                if policy.state == "awaiting" && confirmed >= policy.quorum {
                    policy.state = "cooldown".to_string();
                    policy.ready_at = now.clone();
                    let due = parse_time(&now)
                        .unwrap_or_else(|| Utc::now().fixed_offset())
                        + Duration::hours(policy.cooling_hours);
                    policy.release_at = due.to_rfc3339();
                    policy.updated_at = now.clone();
                    if policy.cooling_hours <= 0 {
                        release_now_in(&tx, &now, &mut policy)?;
                    } else {
                        save_policy_in(&tx, &policy, &now)?;
                        let detail = format!(
                            "见证人确认已达到门槛，进入 {} 小时冷却期，预计 {} 释放",
                            policy.cooling_hours,
                            policy.release_at
                        );
                        tx.execute(
                            "INSERT INTO trigger_events (created_at, kind, stage, detail) VALUES (?1,'release.cooldown',3,?2)",
                            params![now, detail],
                        )?;
                    }
                } else {
                    policy.updated_at = now.clone();
                    save_policy_in(&tx, &policy, &now)?;
                    let detail = format!(
                        "见证人「{}」已确认（{confirmed}/{}）",
                        policy.verifiers[index].name, policy.quorum
                    );
                    tx.execute(
                        "INSERT INTO trigger_events (created_at, kind, stage, detail) VALUES (?1,'release.verifier_confirmed',3,?2)",
                        params![now, detail],
                    )?;
                }
            } else {
                if policy.state != "awaiting" && policy.state != "cooldown" {
                    return Ok(Err(DomainError::Conflict(
                        "当前不在等待见证人确认的阶段".to_string(),
                    )));
                }
                policy.verifiers[index].declined_at = now.clone();
                policy.state = "declined".to_string();
                policy.ready_at.clear();
                policy.release_at.clear();
                policy.updated_at = now.clone();
                save_policy_in(&tx, &policy, &now)?;
                let detail = format!("见证人「{}」拒绝确认，释放已暂停", policy.verifiers[index].name);
                tx.execute(
                    "INSERT INTO trigger_events (created_at, kind, stage, detail) VALUES (?1,'release.declined',3,?2)",
                    params![now, detail],
                )?;
            }
            tx.commit()?;
            Ok(Ok(serde_json::json!({
                "decision": decision,
                "verifierName": policy.verifiers[index].name,
                "state": policy.state,
                "quorum": policy.quorum,
                "confirmedCount": policy.verifiers.iter().filter(|v| !v.confirmed_at.is_empty()).count(),
                "coolingHours": policy.cooling_hours,
                "releaseAt": policy.release_at,
                "released": policy.state == "released",
            })))
        })
        .map_err(DomainError::Store)?;
    outcome
}

/// Render-only lookup for `/verify/<token>` so the page can show the holder's
/// first name/state without exposing the verifier list or any assets.
pub fn public_prompt(store: &Store, token: &str) -> Result<serde_json::Value, DomainError> {
    if token.is_empty() || !handoff::valid_token(token) {
        return Err(DomainError::NotFound("见证人确认链接无效".to_string()));
    }
    let found = store
        .read(|conn| {
            let policy = load_policy_in(conn)?;
            let Some(v) = policy.verifiers.iter().find(|v| v.token == token) else {
                return Ok(None);
            };
            let holder: String = conn
                .query_row(
                    "SELECT coalesce(full_name,'') FROM user_profile WHERE id=1",
                    [],
                    |row| row.get(0),
                )
                .optional()?
                .unwrap_or_default();
            Ok(Some(serde_json::json!({
                "holderName": holder,
                "verifierName": v.name,
                "state": policy.state,
                "confirmed": !v.confirmed_at.is_empty(),
                "declined": !v.declined_at.is_empty(),
                "quorum": policy.quorum,
                "coolingHours": policy.cooling_hours,
                "releaseAt": policy.release_at,
            })))
        })
        .map_err(DomainError::from)?;
    found.ok_or_else(|| DomainError::NotFound("见证人确认链接无效".to_string()))
}

/// Reset the current release round (holder checked in or rebooted trigger).
/// Keeps verifier definitions/tokens but clears confirmations and timestamps.
pub fn reset_round_in(conn: &Connection, at: &str, audit_event: bool) -> rusqlite::Result<bool> {
    let mut policy = load_policy_in(conn)?;
    let active = policy.state != "idle"
        || policy
            .verifiers
            .iter()
            .any(|v| !v.confirmed_at.is_empty() || !v.declined_at.is_empty());
    if !active {
        return Ok(false);
    }
    policy.state = "idle".to_string();
    policy.awaiting_at.clear();
    policy.ready_at.clear();
    policy.release_at.clear();
    policy.released_at.clear();
    policy.updated_at = at.to_string();
    for v in &mut policy.verifiers {
        v.confirmed_at.clear();
        v.declined_at.clear();
    }
    save_policy_in(conn, &policy, at)?;
    if audit_event {
        conn.execute(
            "INSERT INTO trigger_events (created_at, kind, stage, detail) VALUES (?1,'release.reset',0,'持有人签到，可信释放本轮重置')",
            [at],
        )?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use digilegacy_store::Store;

    fn test_store() -> Store {
        Store::open_in_memory(None).unwrap()
    }

    fn config(quorum: i64, cooling: i64) -> ConfigureInput {
        ConfigureInput {
            enabled: true,
            quorum,
            cooling_hours: cooling,
            verifiers: vec![
                VerifierInput {
                    id: None,
                    name: "王见证".to_string(),
                    relation: Some("同事".to_string()),
                    email: Some("w1@example.com".to_string()),
                    phone: None,
                },
                VerifierInput {
                    id: None,
                    name: "李见证".to_string(),
                    relation: Some("邻居".to_string()),
                    email: Some("w2@example.com".to_string()),
                    phone: None,
                },
            ],
        }
    }

    #[test]
    fn configure_rotates_tokens_and_validates_quorum() {
        let store = test_store();
        let first = configure(&store, &config(1, 24)).unwrap();
        assert_eq!(first["enabled"], true);
        assert_eq!(first["verifiers"].as_array().unwrap().len(), 2);
        let token_a = first["verifiers"][0]["verifyPath"]
            .as_str()
            .unwrap()
            .to_string();
        let second = configure(&store, &config(1, 24)).unwrap();
        let token_b = second["verifiers"][0]["verifyPath"]
            .as_str()
            .unwrap()
            .to_string();
        assert_ne!(token_a, token_b);

        let bad = ConfigureInput {
            enabled: true,
            quorum: 2,
            cooling_hours: 24,
            verifiers: vec![],
        };
        assert!(matches!(
            configure(&store, &bad),
            Err(DomainError::Invalid(_))
        ));
    }

    #[test]
    fn gate_enters_awaiting_then_quorum_cooldown_then_releases() {
        let store = test_store();
        configure(&store, &config(1, 24)).unwrap();
        let at = "2026-12-28T10:00:00+08:00";
        let outcome = store.write(|conn| Ok(gate_stage4_in(conn, at)?)).unwrap();
        assert_eq!(outcome, Stage4Outcome::Waiting);
        let after_gate = view(&store).unwrap();
        assert_eq!(after_gate["state"], "awaiting");
        assert_eq!(after_gate["released"], false);
        let outbox: i64 = store
            .read(|conn| {
                conn.query_row(
                    "SELECT count(*) FROM notification_outbox WHERE kind='release.verifier'",
                    [],
                    |r| r.get(0),
                )
            })
            .unwrap();
        assert_eq!(outbox, 2);

        let token = view(&store).unwrap()["verifiers"][0]["verifyPath"]
            .as_str()
            .unwrap()
            .trim_start_matches("/verify/")
            .to_string();
        let decided = decide(&store, &token, "confirm").unwrap();
        assert_eq!(decided["state"], "cooldown");
        assert_eq!(decided["released"], false);
        let view_after = view(&store).unwrap();
        assert!(view_after["releaseAt"].as_str().unwrap().contains("T"));
        assert_eq!(view_after["released"], false);

        // One validator before the cooling window ends keeps waiting.
        let early = "2026-12-28T11:00:00+08:00";
        let wait = store
            .write(|conn| Ok(gate_stage4_in(conn, early)?))
            .unwrap();
        assert_eq!(wait, Stage4Outcome::Waiting);

        let release_at = view_after["releaseAt"].as_str().unwrap().to_string();
        let late = (parse_time(&release_at).unwrap() + Duration::minutes(5)).to_rfc3339();
        let released = store
            .write(|conn| Ok(gate_stage4_in(conn, &late)?))
            .unwrap();
        assert_eq!(released, Stage4Outcome::ReleasedNow);
        let final_view = view(&store).unwrap();
        assert_eq!(final_view["state"], "released");
        assert_eq!(final_view["released"], true);
        let links: i64 = store
            .read(|conn| conn.query_row("SELECT count(*) FROM handoff_links", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(links, 1);
    }

    #[test]
    fn quorum_two_needs_both_and_decline_blocks_release() {
        let store = test_store();
        configure(&store, &config(2, 0)).unwrap();
        let at = "2026-12-28T10:00:00+08:00";
        store.write(|conn| Ok(gate_stage4_in(conn, at)?)).unwrap();
        let view1 = view(&store).unwrap();
        let token1 = view1["verifiers"][0]["verifyPath"]
            .as_str()
            .unwrap()
            .trim_start_matches("/verify/")
            .to_string();
        let token2 = view1["verifiers"][1]["verifyPath"]
            .as_str()
            .unwrap()
            .trim_start_matches("/verify/")
            .to_string();
        let one = decide(&store, &token1, "confirm").unwrap();
        assert_eq!(one["state"], "awaiting");
        assert_eq!(one["confirmedCount"], 1);
        let two = decide(&store, &token2, "confirm").unwrap();
        assert_eq!(two["state"], "released");
        assert_eq!(two["released"], true);

        // A fresh round where one verifier declines blocks the automatic release.
        let store2 = test_store();
        configure(&store2, &config(2, 0)).unwrap();
        store2.write(|conn| Ok(gate_stage4_in(conn, at)?)).unwrap();
        let view2 = view(&store2).unwrap();
        let t2 = view2["verifiers"][0]["verifyPath"]
            .as_str()
            .unwrap()
            .trim_start_matches("/verify/")
            .to_string();
        let declined = decide(&store2, &t2, "decline").unwrap();
        assert_eq!(declined["state"], "declined");
        assert_eq!(declined["released"], false);
    }

    #[test]
    fn reset_round_clears_verifier_confirmations() {
        let store = test_store();
        configure(&store, &config(1, 24)).unwrap();
        let at = "2026-12-28T10:00:00+08:00";
        store.write(|conn| Ok(gate_stage4_in(conn, at)?)).unwrap();
        let token = view(&store).unwrap()["verifiers"][0]["verifyPath"]
            .as_str()
            .unwrap()
            .trim_start_matches("/verify/")
            .to_string();
        decide(&store, &token, "confirm").unwrap();
        assert_eq!(view(&store).unwrap()["state"], "cooldown");
        store
            .write(|conn| Ok(reset_round_in(conn, "2026-12-28T10:30:00+08:00", true)?))
            .unwrap();
        let after = view(&store).unwrap();
        assert_eq!(after["state"], "idle");
        assert_eq!(after["confirmedCount"], 0);
        assert_eq!(after["enabled"], true);
    }
}
