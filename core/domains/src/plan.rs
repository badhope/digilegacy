//! DOM-03 plan: holder profile, heirs and the DMS trigger lifecycle.
//!
//! The trigger is a small state machine over `dms_config` plus an append-only
//! `trigger_events` ledger. Reads never mutate; `configure` and `evaluate` do.
//! A check-in clears any active trigger and resets the timer.

use chrono::{DateTime, Duration, FixedOffset, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use digilegacy_store::{Store, StoreError};

use crate::assets::DomainError;
use crate::notify;

const MAX_DAYS: i64 = 365;
const MAX_PAUSE_DAYS: i64 = 3650;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Holder {
    pub name: String,
    pub email: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heir {
    pub id: String,
    pub name: String,
    pub role: String,
    pub email: String,
    pub phone: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trigger {
    pub mode: String,
    pub days: i64,
    pub status: String,
    pub last_check_in: String,
    pub next_check_at: String,
    pub paused_until: String,
    pub triggered_at: String,
    pub stage: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TriggerEvent {
    pub id: String,
    pub created_at: String,
    pub kind: String,
    pub stage: i64,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventPage {
    pub items: Vec<TriggerEvent>,
    pub next_cursor: Option<String>,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub holder: Holder,
    pub heirs: Vec<Heir>,
    pub trigger: Trigger,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureInput {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub days: Option<i64>,
    /// 0 clears the pause; a positive value pauses for that many days.
    #[serde(default)]
    pub pause_days: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventsInput {
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

struct DmsConfig {
    enabled: i64,
    days: i64,
    stage1_days: i64,
    stage2_days: i64,
    stage3_days: i64,
    last_check_in: String,
    paused_until: String,
    triggered_at: String,
    stage: i64,
}

fn read_config(conn: &Connection) -> rusqlite::Result<Option<DmsConfig>> {
    conn.query_row(
        "SELECT enabled, check_in_interval_days, stage1_wait_days, stage2_wait_days,
                stage3_wait_days, coalesce(last_check_in,''), coalesce(paused_until,''),
                coalesce(triggered_at,''), coalesce(trigger_stage,0)
         FROM dms_config WHERE id=1",
        [],
        |r| {
            Ok(DmsConfig {
                enabled: r.get(0)?,
                days: r.get(1)?,
                stage1_days: r.get(2)?,
                stage2_days: r.get(3)?,
                stage3_days: r.get(4)?,
                last_check_in: r.get(5)?,
                paused_until: r.get(6)?,
                triggered_at: r.get(7)?,
                stage: r.get(8)?,
            })
        },
    )
    .optional()
}

fn parse_time(value: &str) -> Option<DateTime<FixedOffset>> {
    value.parse::<DateTime<FixedOffset>>().ok()
}

fn status_for(config: &DmsConfig, now: DateTime<FixedOffset>) -> &'static str {
    if !config.triggered_at.is_empty() {
        "triggered"
    } else if parse_time(&config.paused_until)
        .map(|p| p > now)
        .unwrap_or(false)
    {
        "paused"
    } else if config.enabled != 0 {
        "armed"
    } else {
        "off"
    }
}

fn trigger_from(config: &DmsConfig, now: DateTime<FixedOffset>) -> Trigger {
    let status = status_for(config, now).to_string();
    let next_check_at = parse_time(&config.last_check_in)
        .map(|last| (last + Duration::days(config.days)).to_rfc3339())
        .unwrap_or_default();
    Trigger {
        mode: "dms".to_string(),
        days: config.days,
        status,
        last_check_in: config.last_check_in.clone(),
        next_check_at,
        paused_until: config.paused_until.clone(),
        triggered_at: config.triggered_at.clone(),
        stage: config.stage,
    }
}

fn load_trigger(conn: &Connection) -> rusqlite::Result<Trigger> {
    let now = Utc::now().fixed_offset();
    match read_config(conn)? {
        Some(config) => Ok(trigger_from(&config, now)),
        None => Ok(Trigger {
            mode: "dms".to_string(),
            days: 30,
            status: "off".to_string(),
            last_check_in: String::new(),
            next_check_at: String::new(),
            paused_until: String::new(),
            triggered_at: String::new(),
            stage: 0,
        }),
    }
}

fn insert_event(
    conn: &Connection,
    at: &str,
    kind: &str,
    stage: i64,
    detail: &str,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO trigger_events (created_at, kind, stage, detail) VALUES (?1,?2,?3,?4)",
        params![at, kind, stage, detail],
    )?;
    Ok(conn.last_insert_rowid())
}

/// 本轮签到周期内是否已经发过同类提醒（事件时间晚于上次签到即算）。
fn reminder_sent_since(
    conn: &Connection,
    kind: &str,
    since: DateTime<FixedOffset>,
) -> rusqlite::Result<bool> {
    let latest: Option<String> = conn
        .query_row(
            "SELECT created_at FROM trigger_events WHERE kind=?1 ORDER BY id DESC LIMIT 1",
            [kind],
            |r| r.get(0),
        )
        .optional()?;
    Ok(latest
        .and_then(|value| parse_time(&value))
        .map(|at| at > since)
        .unwrap_or(false))
}

const MAX_HEIRS: usize = 20;
const MAX_NAME: usize = 120;
const MAX_ROLE: usize = 80;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInput {
    pub name: String,
    /// Holder's own email for check-in reminders. `None` keeps the stored
    /// value; `Some("")` clears it.
    #[serde(default)]
    pub email: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeirInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub is_executor: Option<bool>,
}

fn clean_email(value: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(value) = value else { return Ok(None) };
    let email = value.trim();
    if email.is_empty() {
        return Ok(Some(String::new()));
    }
    if email.chars().count() > 254 || email.chars().any(char::is_control) {
        return Err(DomainError::Invalid("继承人邮箱格式不正确".to_string()));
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
        || email.chars().any(char::is_whitespace)
    {
        return Err(DomainError::Invalid("继承人邮箱格式不正确".to_string()));
    }
    Ok(Some(email.to_string()))
}

fn clean_phone(value: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(value) = value else { return Ok(None) };
    let phone = value.trim();
    if phone.is_empty() {
        return Ok(Some(String::new()));
    }
    if phone.chars().count() > 40 || phone.chars().any(char::is_control) {
        return Err(DomainError::Invalid("继承人电话格式不正确".to_string()));
    }
    Ok(Some(phone.to_string()))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeirsInput {
    pub heirs: Vec<HeirInput>,
}

fn clean_text(value: &str, max: usize, field: &str) -> Result<String, DomainError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid(format!("{field}不能为空")));
    }
    if trimmed.chars().count() > max {
        return Err(DomainError::Invalid(format!(
            "{field}不能超过 {max} 个字符"
        )));
    }
    Ok(trimmed.to_string())
}

/// Update the holder display name. The rest of the profile is untouched.
pub fn set_profile(store: &Store, input: &ProfileInput) -> Result<Plan, DomainError> {
    let name = clean_text(&input.name, MAX_NAME, "持有人姓名")?;
    let email = match input.email.as_deref() {
        Some(value) => clean_email(Some(value))?.unwrap_or_default(),
        None => String::new(),
    };
    let now = Utc::now().to_rfc3339();
    store
        .write(|conn| {
            conn.execute(
                "INSERT INTO user_profile (id, full_name, email, created_at, updated_at)
                 VALUES (1, ?1, ?2, ?3, ?3)
                 ON CONFLICT(id) DO UPDATE SET full_name=excluded.full_name,
                     email=CASE WHEN ?4=1 THEN excluded.email ELSE user_profile.email END,
                     updated_at=excluded.updated_at",
                params![name, email, now, i64::from(input.email.is_some())],
            )?;
            Ok(())
        })
        .map_err(DomainError::from)?;
    get(store)
}

/// Replace the heir list in one transaction.
///
/// Rows with an `id` are updated in place (and keep their phone/email/notes);
/// rows without one are appended; omitted rows are deleted. At most one heir
/// can be marked executor.
pub fn set_heirs(store: &Store, input: &HeirsInput) -> Result<Plan, DomainError> {
    if input.heirs.len() > MAX_HEIRS {
        return Err(DomainError::Invalid(format!(
            "继承人不能超过 {MAX_HEIRS} 人"
        )));
    }
    let mut seen = std::collections::HashSet::new();
    let mut executor_count = 0;
    let mut rows = Vec::with_capacity(input.heirs.len());
    for heir in &input.heirs {
        let name = clean_text(&heir.name, MAX_NAME, "继承人姓名")?;
        let role = heir.role.clone().unwrap_or_default();
        let role = role.trim();
        if role.chars().count() > MAX_ROLE {
            return Err(DomainError::Invalid(format!(
                "继承关系不能超过 {MAX_ROLE} 个字符"
            )));
        }
        let email = clean_email(heir.email.as_deref())?;
        let phone = clean_phone(heir.phone.as_deref())?;
        let is_executor = heir.is_executor.unwrap_or(false);
        if is_executor {
            executor_count += 1;
        }
        let id = match heir
            .id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(value) => Some(
                value
                    .parse::<i64>()
                    .map_err(|_| DomainError::Invalid(format!("继承人 ID 无效: {value}")))?,
            ),
            None => None,
        };
        if let Some(id) = id {
            if !seen.insert(id) {
                return Err(DomainError::Invalid(format!("继承人 ID 重复: {id}")));
            }
        }
        rows.push((id, name, role.to_string(), email, phone, is_executor));
    }
    if executor_count > 1 {
        return Err(DomainError::Invalid("只能指定一位主要执行人".to_string()));
    }

    let now = Utc::now().to_rfc3339();
    store
        .write(|conn| {
            let tx = conn.transaction()?;
            let mut keep_ids = Vec::with_capacity(rows.len());
            for (index, (id, name, role, email, phone, is_executor)) in rows.iter().enumerate() {
                let sort_order = (index + 1) as i64;
                match id {
                    Some(id) => {
                        let changed = tx.execute(
                            "UPDATE heirs
                             SET name=?2, relation=?3, is_executor=?4, sort_order=?5,
                                 email=COALESCE(?7, email), phone=COALESCE(?8, phone), updated_at=?6
                             WHERE id=?1",
                            params![
                                id, name, role, i64::from(*is_executor), sort_order, now, email, phone
                            ],
                        )?;
                        if changed == 0 {
                            return Err(StoreError::Sql(rusqlite::Error::QueryReturnedNoRows));
                        }
                        keep_ids.push(*id);
                    }
                    None => {
                        tx.execute(
                            "INSERT INTO heirs (name, relation, email, phone, is_executor, sort_order, created_at, updated_at)
                             VALUES (?1, ?2, COALESCE(?3,''), COALESCE(?4,''), ?5, ?6, ?7, ?7)",
                            params![name, role, email, phone, i64::from(*is_executor), sort_order, now],
                        )?;
                        keep_ids.push(tx.last_insert_rowid());
                    }
                }
            }
            if keep_ids.is_empty() {
                tx.execute("DELETE FROM heirs", [])?;
            } else {
                let placeholders = (1..=keep_ids.len())
                    .map(|index| format!("?{index}"))
                    .collect::<Vec<_>>()
                    .join(",");
                let sql = format!("DELETE FROM heirs WHERE id NOT IN ({placeholders})");
                tx.execute(&sql, rusqlite::params_from_iter(keep_ids))?;
            }
            tx.commit()?;
            Ok(())
        })
        .map_err(|error| match error {
            StoreError::Sql(rusqlite::Error::QueryReturnedNoRows) => {
                DomainError::NotFound("继承人不存在".to_string())
            }
            other => DomainError::from(other),
        })?;
    get(store)
}

pub fn get(store: &Store) -> Result<Plan, DomainError> {
    store
        .read(|conn| {
            let holder = conn
                .query_row(
                    "SELECT coalesce(full_name,''), coalesce(email,''), coalesce(updated_at,'')
                     FROM user_profile WHERE id=1",
                    [],
                    |r| {
                        Ok(Holder {
                            name: r.get(0)?,
                            email: r.get(1)?,
                            updated_at: r.get(2)?,
                        })
                    },
                )
                .optional()?
                .unwrap_or(Holder {
                    name: String::new(),
                    email: String::new(),
                    updated_at: String::new(),
                });

            let mut stmt = conn.prepare(
                "SELECT id, name, CASE WHEN is_executor != 0 THEN 'executor'
                                       ELSE coalesce(nullif(relation,''), 'heir') END,
                        coalesce(email,''), coalesce(phone,'')
                 FROM heirs ORDER BY sort_order, id",
            )?;
            let heirs = stmt
                .query_map([], |r| {
                    Ok(Heir {
                        id: r.get::<_, i64>(0)?.to_string(),
                        name: r.get(1)?,
                        role: r.get(2)?,
                        email: r.get(3)?,
                        phone: r.get(4)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;

            let trigger = load_trigger(conn)?;
            Ok(Plan {
                holder,
                heirs,
                trigger,
            })
        })
        .map_err(DomainError::from)
}

pub fn configure(store: &Store, input: &ConfigureInput) -> Result<Trigger, DomainError> {
    if let Some(days) = input.days {
        if !(1..=MAX_DAYS).contains(&days) {
            return Err(DomainError::Invalid(format!(
                "签到间隔必须在 1..={MAX_DAYS} 天之间"
            )));
        }
    }
    if let Some(pause_days) = input.pause_days {
        if !(0..=MAX_PAUSE_DAYS).contains(&pause_days) {
            return Err(DomainError::Invalid(format!(
                "暂停天数必须在 0..={MAX_PAUSE_DAYS} 天之间"
            )));
        }
    }

    store
        .write(|conn| {
            let now = Utc::now().fixed_offset();
            let Some(current) = read_config(conn)? else {
                return Ok(Trigger {
                    mode: "dms".to_string(),
                    days: 30,
                    status: "off".to_string(),
                    last_check_in: String::new(),
                    next_check_at: String::new(),
                    paused_until: String::new(),
                    triggered_at: String::new(),
                    stage: 0,
                });
            };
            let enabled = input.enabled.unwrap_or(current.enabled != 0);
            let days = input.days.unwrap_or(current.days);
            let paused_until = match input.pause_days {
                Some(0) => String::new(),
                Some(n) => (now + Duration::days(n)).to_rfc3339(),
                None => current.paused_until.clone(),
            };
            let detail = format!(
                "enabled={};days={};pauseDays={}",
                enabled,
                days,
                input
                    .pause_days
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "-".to_string())
            );
            let clear_trigger = !enabled || input.pause_days.map(|n| n > 0).unwrap_or(false);
            conn.execute(
                "UPDATE dms_config SET enabled=?1, check_in_interval_days=?2, paused_until=?3,
                 triggered_at=CASE WHEN ?4=1 THEN '' ELSE triggered_at END,
                 trigger_stage=CASE WHEN ?4=1 THEN 0 ELSE trigger_stage END
                 WHERE id=1",
                params![
                    if enabled { 1 } else { 0 },
                    days,
                    paused_until,
                    if clear_trigger { 1 } else { 0 }
                ],
            )?;
            if clear_trigger {
                crate::release::reset_round_in(conn, &now.to_rfc3339(), false)?;
            }
            insert_event(conn, &now.to_rfc3339(), "configure", 0, &detail)?;
            Ok(load_trigger(conn)?)
        })
        .map_err(DomainError::from)
}

pub fn evaluate(store: &Store) -> Result<Trigger, DomainError> {
    store
        .write(|conn| {
            let now = Utc::now().fixed_offset();
            let Some(mut config) = read_config(conn)? else {
                return Ok(load_trigger(conn)?);
            };
            let status = status_for(&config, now);
            if status == "paused" || status == "off" {
                return Ok(trigger_from(&config, now));
            }

            if !config.triggered_at.is_empty() {
                let Some(started) = parse_time(&config.triggered_at) else {
                    return Ok(trigger_from(&config, now));
                };
                if config.stage >= 4 {
                    return Ok(trigger_from(&config, now));
                }
                let elapsed = now.signed_duration_since(started);
                let total_due = elapsed
                    >= Duration::days(config.stage1_days + config.stage2_days + config.stage3_days);
                let target = if total_due {
                    4
                } else if elapsed >= Duration::days(config.stage1_days + config.stage2_days) {
                    3
                } else if elapsed >= Duration::days(config.stage1_days) {
                    2
                } else {
                    1
                };
                // Advance only the ordinary notification stages here (1..=3).
                let stage_cap = target.min(3);
                if stage_cap > config.stage {
                    for stage in (config.stage + 1)..=stage_cap {
                        let (kind, detail) = match stage {
                            2 => ("stage2", "第一等待期结束，进入第二通知阶段"),
                            3 => ("stage3", "第二等待期结束，进入第三通知阶段"),
                            _ => ("stage1", "触发开始，进入第一等待阶段"),
                        };
                        let event_id = insert_event(conn, &now.to_rfc3339(), kind, stage, detail)?;
                        notify::enqueue_stage(conn, &now.to_rfc3339(), event_id, stage)?;
                    }
                    conn.execute(
                        "UPDATE dms_config SET trigger_stage=?1 WHERE id=1",
                        params![stage_cap],
                    )?;
                    config.stage = stage_cap;
                }
                if total_due {
                    // Stage 4 is gated by trusted release when verifiers are
                    // configured; otherwise the legacy immediate handoff stays.
                    match crate::release::gate_stage4_in(conn, &now.to_rfc3339())? {
                        crate::release::Stage4Outcome::Legacy => {
                            let at = now.to_rfc3339();
                            let event_id = insert_event(
                                conn,
                                &at,
                                "final",
                                4,
                                "全部等待期结束，进入最终交付阶段",
                            )?;
                            notify::enqueue_final(conn, &at, event_id)?;
                            conn.execute("UPDATE dms_config SET trigger_stage=4 WHERE id=1", [])?;
                            config.stage = 4;
                        }
                        crate::release::Stage4Outcome::Waiting => {
                            // Keep the trigger at stage 3 while verifiers confirm
                            // or the cooling window elapses.
                            if config.stage < 3 {
                                conn.execute(
                                    "UPDATE dms_config SET trigger_stage=3 WHERE id=1",
                                    [],
                                )?;
                                config.stage = 3;
                            }
                        }
                        crate::release::Stage4Outcome::ReleasedNow => {
                            config.stage = 4;
                        }
                    }
                }
                return Ok(trigger_from(&config, now));
            }

            if config.enabled == 0 {
                return Ok(trigger_from(&config, now));
            }
            let Some(last) = parse_time(&config.last_check_in) else {
                return Ok(trigger_from(&config, now));
            };
            let due_at = last + Duration::days(config.days);
            if now < due_at {
                let remaining = due_at.signed_duration_since(now);
                let bucket = if remaining <= Duration::days(1) {
                    Some(("remind.1d", "1 天", notify::REMIND_LEAD_1D))
                } else if remaining <= Duration::days(7) {
                    Some(("remind.7d", "7 天", notify::REMIND_LEAD_7D))
                } else {
                    None
                };
                if let Some((kind, label, bucket)) = bucket {
                    if !reminder_sent_since(conn, kind, last)? {
                        let at = now.to_rfc3339();
                        let event_id = insert_event(
                            conn,
                            &at,
                            kind,
                            0,
                            &format!("距离下次签到不足 {label}，向持有人发送签到提醒"),
                        )?;
                        let token = crate::checkin::issue_token(conn, &at)?;
                        notify::enqueue_holder_reminder(conn, &at, event_id, bucket, Some(&token))?;
                    }
                }
                return Ok(trigger_from(&config, now));
            }

            let started = now.to_rfc3339();
            conn.execute(
                "UPDATE dms_config SET triggered_at=?1, trigger_stage=1 WHERE id=1",
                params![started],
            )?;
            let event_id = insert_event(
                conn,
                &started,
                "stage1",
                1,
                "签到超期，触发链启动，进入第一等待阶段",
            )?;
            notify::enqueue_stage(conn, &started, event_id, 1)?;
            let token = crate::checkin::issue_token(conn, &started)?;
            notify::enqueue_holder_reminder(
                conn,
                &started,
                event_id,
                notify::REMIND_DUE,
                Some(&token),
            )?;
            config.triggered_at = started;
            config.stage = 1;
            Ok(trigger_from(&config, now))
        })
        .map_err(DomainError::from)
}

pub fn events(store: &Store, input: &EventsInput) -> Result<EventPage, DomainError> {
    let limit = input.limit.unwrap_or(20).clamp(1, 100);
    let cursor = match input.cursor.as_deref() {
        Some("") | None => None,
        Some(value) => Some(
            value
                .parse::<i64>()
                .map_err(|_| DomainError::Invalid("cursor 必须是事件 id".to_string()))?,
        ),
    };
    store
        .read(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, created_at, kind, stage, detail FROM trigger_events
                 WHERE (?1 IS NULL OR id < ?1)
                 ORDER BY id DESC LIMIT ?2",
            )?;
            let mut items = stmt
                .query_map(params![cursor, limit + 1], |r| {
                    Ok(TriggerEvent {
                        id: r.get::<_, i64>(0)?.to_string(),
                        created_at: r.get(1)?,
                        kind: r.get(2)?,
                        stage: r.get(3)?,
                        detail: r.get(4)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let has_more = items.len() as i64 > limit;
            if has_more {
                items.truncate(limit as usize);
            }
            let next_cursor = if has_more {
                items.last().map(|event| event.id.clone())
            } else {
                None
            };
            let total: i64 =
                conn.query_row("SELECT count(*) FROM trigger_events", [], |r| r.get(0))?;
            Ok(EventPage {
                items,
                next_cursor,
                total,
            })
        })
        .map_err(DomainError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_plan_has_default_trigger() {
        let store = Store::open_in_memory(None).unwrap();
        let plan = get(&store).unwrap();
        assert_eq!(plan.holder.name, "");
        assert!(plan.heirs.is_empty());
        assert_eq!(plan.trigger.days, 30);
        assert_eq!(plan.trigger.status, "off");
    }

    #[test]
    fn profile_and_heirs_crud_roundtrip() {
        let store = Store::open_in_memory(None).unwrap();
        let profile = set_profile(
            &store,
            &ProfileInput {
                name: "  林知远  ".to_string(),
                email: Some("holder@example.com".to_string()),
            },
        )
        .unwrap();
        assert_eq!(profile.holder.name, "林知远");

        let first = set_heirs(
            &store,
            &HeirsInput {
                heirs: vec![HeirInput {
                    id: None,
                    name: "林若岚".to_string(),
                    role: Some("配偶".to_string()),
                    email: Some("lin@example.com".to_string()),
                    phone: Some("+86 13800000001".to_string()),
                    is_executor: Some(true),
                }],
            },
        )
        .unwrap();
        assert_eq!(first.heirs.len(), 1);
        assert_eq!(first.heirs[0].role, "executor");
        assert_eq!(first.heirs[0].email, "lin@example.com");
        assert_eq!(first.heirs[0].phone, "+86 13800000001");
        let first_id = first.heirs[0].id.clone();

        let updated = set_heirs(
            &store,
            &HeirsInput {
                heirs: vec![
                    HeirInput {
                        id: Some(first_id.clone()),
                        name: "林若岚（更新）".to_string(),
                        role: Some("配偶".to_string()),
                        email: None,
                        phone: None,
                        is_executor: Some(true),
                    },
                    HeirInput {
                        id: None,
                        name: "林一川".to_string(),
                        role: Some("子女".to_string()),
                        email: Some("lin1@example.com".to_string()),
                        phone: Some("13900000002".to_string()),
                        is_executor: None,
                    },
                ],
            },
        )
        .unwrap();
        assert_eq!(updated.heirs.len(), 2);
        assert_eq!(updated.heirs[0].id, first_id);
        assert_eq!(updated.heirs[0].name, "林若岚（更新）");
        assert_eq!(updated.heirs[0].email, "lin@example.com");
        assert_eq!(updated.heirs[1].name, "林一川");
        assert_eq!(updated.heirs[1].email, "lin1@example.com");
        let second_id = updated.heirs[1].id.clone();

        let removed = set_heirs(
            &store,
            &HeirsInput {
                heirs: vec![HeirInput {
                    id: Some(second_id),
                    name: "林一川".to_string(),
                    role: Some("子女".to_string()),
                    email: None,
                    phone: None,
                    is_executor: None,
                }],
            },
        )
        .unwrap();
        assert_eq!(removed.heirs.len(), 1);
        assert_eq!(removed.heirs[0].name, "林一川");
        assert_eq!(removed.heirs[0].role, "子女");
    }

    #[test]
    fn plan_mutations_reject_invalid_input() {
        let store = Store::open_in_memory(None).unwrap();
        assert!(matches!(
            set_profile(
                &store,
                &ProfileInput {
                    name: "   ".to_string(),
                    email: None,
                },
            ),
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            set_heirs(
                &store,
                &HeirsInput {
                    heirs: vec![
                        HeirInput {
                            id: None,
                            name: "甲".to_string(),
                            role: None,
                            email: None,
                            phone: None,
                            is_executor: Some(true),
                        },
                        HeirInput {
                            id: None,
                            name: "乙".to_string(),
                            role: None,
                            email: None,
                            phone: None,
                            is_executor: Some(true),
                        }
                    ],
                },
            ),
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            set_heirs(
                &store,
                &HeirsInput {
                    heirs: vec![HeirInput {
                        id: Some("999".to_string()),
                        name: "甲".to_string(),
                        role: None,
                        email: None,
                        phone: None,
                        is_executor: None,
                    }],
                },
            ),
            Err(DomainError::NotFound(_))
        ));
    }

    #[test]
    fn heir_email_validation_and_clear() {
        let store = Store::open_in_memory(None).unwrap();
        for bad in [
            "foo@",
            "@bar.com",
            "foo@bar",
            "foo@@bar.com",
            "foo @bar.com",
        ] {
            let result = set_heirs(
                &store,
                &HeirsInput {
                    heirs: vec![HeirInput {
                        id: None,
                        name: "甲".to_string(),
                        role: None,
                        email: Some(bad.to_string()),
                        phone: None,
                        is_executor: None,
                    }],
                },
            );
            assert!(matches!(result, Err(DomainError::Invalid(_))), "{bad}");
        }
        let saved = set_heirs(
            &store,
            &HeirsInput {
                heirs: vec![HeirInput {
                    id: None,
                    name: "甲".to_string(),
                    role: None,
                    email: Some("ok@example.com".to_string()),
                    phone: None,
                    is_executor: None,
                }],
            },
        )
        .unwrap();
        let cleared = set_heirs(
            &store,
            &HeirsInput {
                heirs: vec![HeirInput {
                    id: Some(saved.heirs[0].id.clone()),
                    name: "甲".to_string(),
                    role: None,
                    email: Some(String::new()),
                    phone: None,
                    is_executor: None,
                }],
            },
        )
        .unwrap();
        assert_eq!(cleared.heirs[0].email, "");
    }

    #[test]
    fn heirs_and_trigger_are_mapped() {
        let store = Store::open_in_memory(None).unwrap();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO user_profile (id, full_name, created_at, updated_at) VALUES (1,'张三','now','now')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO heirs (id,name,relation,is_executor,sort_order,created_at,updated_at) VALUES (1,'李四','配偶',1,1,'now','now')",
                    [],
                )?;
                conn.execute("UPDATE dms_config SET enabled=1, check_in_interval_days=45, last_check_in='2026-11-01T00:00:00+00:00' WHERE id=1", [])?;
                Ok(())
            })
            .unwrap();
        let plan = get(&store).unwrap();
        assert_eq!(plan.holder.name, "张三");
        assert_eq!(plan.heirs[0].role, "executor");
        assert_eq!(plan.trigger.days, 45);
        assert_eq!(plan.trigger.status, "armed");
        assert_eq!(plan.trigger.last_check_in, "2026-11-01T00:00:00+00:00");
        assert!(plan.trigger.next_check_at.starts_with("2026-12-16"));
    }

    #[test]
    fn configure_pause_and_resume_updates_status_and_events() {
        let store = Store::open_in_memory(None).unwrap();
        let paused = configure(
            &store,
            &ConfigureInput {
                enabled: Some(true),
                days: Some(30),
                pause_days: Some(7),
            },
        )
        .unwrap();
        assert_eq!(paused.status, "paused");
        assert!(!paused.paused_until.is_empty());

        let resumed = configure(
            &store,
            &ConfigureInput {
                enabled: Some(true),
                days: Some(30),
                pause_days: Some(0),
            },
        )
        .unwrap();
        assert_eq!(resumed.status, "armed");

        let page = events(
            &store,
            &EventsInput {
                cursor: None,
                limit: Some(20),
            },
        )
        .unwrap();
        assert_eq!(page.total, 2);
        assert_eq!(page.items[0].kind, "configure");
    }

    #[test]
    fn evaluate_due_trigger_starts_once_then_advances() {
        let store = Store::open_in_memory(None).unwrap();
        store
            .write(|conn| {
                conn.execute("UPDATE dms_config SET enabled=1, check_in_interval_days=1, last_check_in='2026-01-01T00:00:00+00:00' WHERE id=1", [])?;
                conn.execute(
                    "INSERT INTO user_profile (full_name, emergency_contact_name, emergency_contact_email, created_at, updated_at)
                     VALUES ('张三','李四','lisi@example.com','2026-01-01','2026-01-01')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO heirs (name, relation, email, created_at, updated_at)
                     VALUES ('王五','子女','wangwu@example.com','2026-01-01','2026-01-01')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let first = evaluate(&store).unwrap();
        assert_eq!(first.status, "triggered");
        assert_eq!(first.stage, 1);

        let again = evaluate(&store).unwrap();
        assert_eq!(again.status, "triggered");
        assert_eq!(again.stage, 1);

        store
            .write(|conn| {
                conn.execute(
                    "UPDATE dms_config SET triggered_at='2020-01-01T00:00:00+00:00' WHERE id=1",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let advanced = evaluate(&store).unwrap();
        assert_eq!(advanced.stage, 4);
        let page = events(
            &store,
            &EventsInput {
                cursor: None,
                limit: Some(20),
            },
        )
        .unwrap();
        assert!(page.items.iter().any(|event| event.kind == "final"));
        let notifications: i64 = store
            .read(|conn| {
                conn.query_row("SELECT count(*) FROM notification_outbox", [], |r| r.get(0))
            })
            .unwrap();
        assert_eq!(
            notifications, 9,
            "阶梯阶段通知 + 超期提醒 + 最终通知各就各位"
        );
        let by_kind: Vec<(String, i64)> = store
            .read(|conn| {
                let mut stmt = conn.prepare(
                    "SELECT kind, count(*) FROM notification_outbox GROUP BY kind ORDER BY kind",
                )?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                Ok(rows)
            })
            .unwrap();
        assert_eq!(
            by_kind,
            vec![
                ("trigger.final".to_string(), 2),
                ("trigger.overdue".to_string(), 1),
                ("trigger.stage1".to_string(), 2),
                ("trigger.stage2".to_string(), 2),
                ("trigger.stage3".to_string(), 2),
            ]
        );
        let (links, body): (i64, String) = store
            .read(|conn| {
                let links =
                    conn.query_row("SELECT count(*) FROM handoff_links", [], |r| r.get(0))?;
                let body = conn.query_row(
                    "SELECT body FROM notification_outbox WHERE kind='trigger.final' LIMIT 1",
                    [],
                    |r| r.get(0),
                )?;
                Ok((links, body))
            })
            .unwrap();
        assert_eq!(links, 1, "final stage issues exactly one handoff link");
        assert!(
            body.contains("/family/"),
            "final notice carries the handoff URL"
        );

        // Re-evaluating an already-final trigger must not mint another link.
        let again = evaluate(&store).unwrap();
        assert_eq!(again.stage, 4);
        let links_after: i64 = store
            .read(|conn| conn.query_row("SELECT count(*) FROM handoff_links", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(links_after, 1);
    }

    #[test]
    fn pre_due_reminders_fire_once_per_bucket_with_checkin_link() {
        let store = Store::open_in_memory(None).unwrap();
        let now = Utc::now();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO user_profile (full_name, email, created_at, updated_at)
                     VALUES ('张三','holder@example.com','2026-01-01','2026-01-01')",
                    [],
                )?;
                conn.execute(
                    "UPDATE dms_config SET enabled=1, check_in_interval_days=30 WHERE id=1",
                    [],
                )?;
                Ok(())
            })
            .unwrap();

        // 距到期 6 天：进入 7 天档
        let last7 = (now - Duration::days(24)).to_rfc3339();
        store
            .write(|conn| {
                conn.execute(
                    "UPDATE dms_config SET last_check_in=?1 WHERE id=1",
                    [&last7],
                )?;
                Ok(())
            })
            .unwrap();
        let trigger = evaluate(&store).unwrap();
        assert_eq!(trigger.status, "armed");
        let (remind_events, outbox, body): (i64, i64, String) = store
            .read(|conn| {
                let ev = conn.query_row(
                    "SELECT count(*) FROM trigger_events WHERE kind='remind.7d'",
                    [],
                    |r| r.get(0),
                )?;
                let out = conn.query_row(
                    "SELECT count(*) FROM notification_outbox WHERE kind='trigger.remind' AND recipient='holder@example.com'",
                    [],
                    |r| r.get(0),
                )?;
                let body = conn.query_row(
                    "SELECT body FROM notification_outbox WHERE kind='trigger.remind' ORDER BY id DESC LIMIT 1",
                    [],
                    |r| r.get(0),
                )?;
                Ok((ev, out, body))
            })
            .unwrap();
        assert_eq!(remind_events, 1);
        assert_eq!(outbox, 1);
        assert!(body.contains("/checkin/"), "提醒里带一次性签到链接: {body}");

        // 反复评估不会重复提醒
        evaluate(&store).unwrap();
        let again: i64 = store
            .read(|conn| {
                conn.query_row(
                    "SELECT count(*) FROM notification_outbox WHERE kind='trigger.remind'",
                    [],
                    |r| r.get(0),
                )
            })
            .unwrap();
        assert_eq!(again, 1);

        // 距到期不足 1 天：进入 1 天档，追加一条
        let last1 = (now - Duration::days(29) - Duration::hours(6)).to_rfc3339();
        store
            .write(|conn| {
                conn.execute(
                    "UPDATE dms_config SET last_check_in=?1 WHERE id=1",
                    [&last1],
                )?;
                Ok(())
            })
            .unwrap();
        evaluate(&store).unwrap();
        let (one_day_events, total): (i64, i64) = store
            .read(|conn| {
                let ev = conn.query_row(
                    "SELECT count(*) FROM trigger_events WHERE kind='remind.1d'",
                    [],
                    |r| r.get(0),
                )?;
                let total = conn.query_row(
                    "SELECT count(*) FROM notification_outbox WHERE kind='trigger.remind'",
                    [],
                    |r| r.get(0),
                )?;
                Ok((ev, total))
            })
            .unwrap();
        assert_eq!(one_day_events, 1);
        assert_eq!(total, 2);
    }

    #[test]
    fn overdue_start_notifies_holder_and_heirs_in_stages() {
        let store = Store::open_in_memory(None).unwrap();
        let now = Utc::now();
        let last = (now - Duration::days(2)).to_rfc3339();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO user_profile (full_name, email, created_at, updated_at)
                     VALUES ('张三','holder@example.com','2026-01-01','2026-01-01')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO heirs (name, relation, email, is_executor, sort_order, created_at, updated_at)
                     VALUES ('王五','子女','wangwu@example.com',1,1,'2026-01-01','2026-01-01')",
                    [],
                )?;
                conn.execute(
                    "UPDATE dms_config SET enabled=1, check_in_interval_days=1, last_check_in=?1,
                     stage1_wait_days=3, stage2_wait_days=7, stage3_wait_days=14 WHERE id=1",
                    [&last],
                )?;
                Ok(())
            })
            .unwrap();
        let trigger = evaluate(&store).unwrap();
        assert_eq!(trigger.stage, 1);
        let rows: Vec<(String, String)> = store
            .read(|conn| {
                let mut stmt =
                    conn.prepare("SELECT kind, recipient FROM notification_outbox ORDER BY id")?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                Ok(rows)
            })
            .unwrap();
        assert!(rows.contains(&(
            "trigger.stage1".to_string(),
            "wangwu@example.com".to_string()
        )));
        assert!(rows.contains(&(
            "trigger.overdue".to_string(),
            "holder@example.com".to_string()
        )));
        assert!(
            rows.iter().all(|(kind, _)| kind != "trigger.remind"),
            "超期后不再发到期前提醒"
        );

        // 重跑 evaluate：幂等，不新增
        evaluate(&store).unwrap();
        let total: i64 = store
            .read(|conn| {
                conn.query_row("SELECT count(*) FROM notification_outbox", [], |r| r.get(0))
            })
            .unwrap();
        assert_eq!(total as usize, rows.len());
    }

    #[test]
    fn invalid_days_are_rejected() {
        let store = Store::open_in_memory(None).unwrap();
        let error = configure(
            &store,
            &ConfigureInput {
                enabled: Some(true),
                days: Some(0),
                pause_days: None,
            },
        )
        .unwrap_err();
        assert!(matches!(error, DomainError::Invalid(_)));
    }
}
