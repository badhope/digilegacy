//! DOM-07 family drill: a family-perspective dry run over the deliverables.
//!
//! A drill records whether someone other than the holder can find, read and
//! act on the exported package without help. It never reads credentials and
//! never mutates assets, heirs or deliverables; it only appends a history row.

use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{Duration, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

use digilegacy_store::Store;

use crate::assets::DomainError;

static DRILL_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Fixed question set, in the order shown to the family member.
pub const DRILL_CHECKS: &[&str] = &[
    "found_package",
    "understood_steps",
    "materials_ready",
    "reach_heir",
    "support_path",
    "independent",
];

pub const DRILL_RESULTS: &[&str] = &["passed", "partial", "blocked"];
pub const DRILL_LOCALES: &[&str] = &["zh-CN", "en-US"];
pub const DRILL_SCENARIOS: &[&str] = &["general", "phone_unreachable", "hospital", "first_day"];

const MAX_TEXT: usize = 1000;
const MAX_NOTE: usize = 300;
const MAX_DURATION_SECONDS: i64 = 86_400;
const HISTORY_LIMIT: i64 = 50;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DrillCheck {
    pub id: String,
    pub ok: bool,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordInput {
    pub checks: Vec<DrillCheck>,
    #[serde(default)]
    pub blockers: String,
    #[serde(default)]
    pub suggestions: String,
    #[serde(default)]
    pub duration_seconds: Option<i64>,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub scenario: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrillRun {
    pub id: String,
    pub started_at: String,
    pub finished_at: String,
    pub result: String,
    pub scenario: String,
    pub platform_count: i64,
    pub check_count: i64,
    pub blocker_count: i64,
    pub checks: Vec<DrillCheck>,
    pub blockers: String,
    pub suggestions: String,
    pub duration_seconds: i64,
    pub plan_complete: bool,
    pub locale: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DrillPage {
    pub items: Vec<DrillRun>,
    pub total: i64,
}

fn clean_text(value: &str, max: usize, label: &str) -> Result<String, DomainError> {
    let text = value.trim();
    if text.chars().count() > max {
        return Err(DomainError::Invalid(format!("{label}不能超过 {max} 字符")));
    }
    Ok(text.to_string())
}

fn validate_checks(checks: &[DrillCheck]) -> Result<Vec<DrillCheck>, DomainError> {
    if checks.len() != DRILL_CHECKS.len() {
        return Err(DomainError::Invalid(format!(
            "演练必须回答全部 {} 个问题",
            DRILL_CHECKS.len()
        )));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut cleaned = Vec::with_capacity(checks.len());
    for check in checks {
        let id = check.id.trim();
        if !DRILL_CHECKS.contains(&id) {
            return Err(DomainError::Invalid(format!("未知演练问题: {id}")));
        }
        if !seen.insert(id.to_string()) {
            return Err(DomainError::Invalid(format!("演练问题重复: {id}")));
        }
        cleaned.push(DrillCheck {
            id: id.to_string(),
            ok: check.ok,
            note: clean_text(&check.note, MAX_NOTE, "问题备注")?,
        });
    }
    // Keep a stable question order regardless of the order submitted.
    cleaned.sort_by_key(|check| {
        DRILL_CHECKS
            .iter()
            .position(|id| *id == check.id)
            .unwrap_or(DRILL_CHECKS.len())
    });
    Ok(cleaned)
}

pub fn result_for(checks: &[DrillCheck]) -> &'static str {
    let blockers = checks.iter().filter(|check| !check.ok).count();
    if blockers == 0 {
        "passed"
    } else if blockers == checks.len() {
        "blocked"
    } else {
        "partial"
    }
}

fn platform_count(conn: &rusqlite::Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT count(DISTINCT coalesce(nullif(trim(p.name),''), '未分类'))
         FROM digital_assets a
         LEFT JOIN platforms p ON p.id = a.platform_id
         WHERE a.status = 'active'",
        [],
        |row| row.get(0),
    )
}

fn plan_complete(conn: &rusqlite::Connection) -> rusqlite::Result<bool> {
    let profile: i64 = conn.query_row(
        "SELECT count(*) FROM user_profile WHERE id=1 AND coalesce(full_name,'') != ''",
        [],
        |row| row.get(0),
    )?;
    let heirs: i64 = conn.query_row("SELECT count(*) FROM heirs", [], |row| row.get(0))?;
    let assets: i64 = conn.query_row(
        "SELECT count(*) FROM digital_assets WHERE status='active'",
        [],
        |row| row.get(0),
    )?;
    let trigger: i64 = conn
        .query_row("SELECT enabled FROM dms_config WHERE id=1", [], |row| {
            row.get(0)
        })
        .unwrap_or(0);
    Ok(profile > 0 && heirs > 0 && assets > 0 && trigger != 0)
}

pub fn record(store: &Store, input: RecordInput) -> Result<DrillRun, DomainError> {
    let checks = validate_checks(&input.checks)?;
    let blockers = clean_text(&input.blockers, MAX_TEXT, "卡点说明")?;
    let suggestions = clean_text(&input.suggestions, MAX_TEXT, "改进建议")?;
    let duration_seconds = input.duration_seconds.unwrap_or(0);
    if !(0..=MAX_DURATION_SECONDS).contains(&duration_seconds) {
        return Err(DomainError::Invalid(format!(
            "演练耗时必须在 0 到 {MAX_DURATION_SECONDS} 秒之间"
        )));
    }
    let locale = input
        .locale
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("zh-CN")
        .to_string();
    if !DRILL_LOCALES.contains(&locale.as_str()) {
        return Err(DomainError::Invalid(format!("不支持的演练语言: {locale}")));
    }
    let scenario = input
        .scenario
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("general")
        .to_string();
    if !DRILL_SCENARIOS.contains(&scenario.as_str()) {
        return Err(DomainError::Invalid(format!(
            "不支持的演练场景: {scenario}"
        )));
    }

    let result = result_for(&checks).to_string();
    let blocker_count = checks.iter().filter(|check| !check.ok).count() as i64;
    let check_count = checks.len() as i64;
    let checks_json = serde_json::to_string(&serde_json::json!({
        "scenario": scenario,
        "checks": checks,
    }))
    .map_err(|error| DomainError::Invalid(format!("演练答案序列化失败: {error}")))?;
    let finished = Utc::now();
    let started = finished - Duration::seconds(duration_seconds);
    let finished_at = finished.to_rfc3339();
    let started_at = started.to_rfc3339();
    let id = format!(
        "drill_{}_{}",
        finished.timestamp_millis(),
        DRILL_COUNTER.fetch_add(1, Ordering::Relaxed)
    );

    store
        .write(|conn| {
            let platforms = platform_count(conn)?;
            let complete = plan_complete(conn)?;
            conn.execute(
                "INSERT INTO drill_runs
                 (id, started_at, finished_at, result, platform_count, check_count, blocker_count,
                  checks_json, blockers, suggestions, duration_seconds, plan_complete, locale, created_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?3)",
                params![
                    id,
                    started_at,
                    finished_at,
                    result,
                    platforms,
                    check_count,
                    blocker_count,
                    checks_json,
                    blockers,
                    suggestions,
                    duration_seconds,
                    i64::from(complete),
                    locale,
                ],
            )?;
            Ok(DrillRun {
                id: id.clone(),
                started_at,
                finished_at: finished_at.clone(),
                result: result.clone(),
                scenario: scenario.clone(),
                platform_count: platforms,
                check_count,
                blocker_count,
                checks,
                blockers,
                suggestions,
                duration_seconds,
                plan_complete: complete,
                locale,
                created_at: finished_at,
            })
        })
        .map_err(DomainError::from)
}

#[derive(Debug, Default, Deserialize)]
struct DrillChecksPayload {
    #[serde(default)]
    scenario: String,
    #[serde(default)]
    checks: Vec<DrillCheck>,
}

/// `checks_json` originally stored a bare array. Keep reading those rows and
/// treat them as the `general` scenario; new rows store `{scenario, checks}`.
fn parse_checks(raw: &str) -> (String, Vec<DrillCheck>) {
    if let Ok(payload) = serde_json::from_str::<DrillChecksPayload>(raw) {
        let scenario = if payload.scenario.trim().is_empty() {
            "general".to_string()
        } else {
            payload.scenario
        };
        return (scenario, payload.checks);
    }
    if let Ok(checks) = serde_json::from_str::<Vec<DrillCheck>>(raw) {
        return ("general".to_string(), checks);
    }
    ("general".to_string(), Vec::new())
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DrillRun> {
    let checks_json: String = row.get(7)?;
    let (scenario, checks) = parse_checks(&checks_json);
    Ok(DrillRun {
        id: row.get(0)?,
        started_at: row.get(1)?,
        finished_at: row.get(2)?,
        result: row.get(3)?,
        scenario,
        platform_count: row.get(4)?,
        check_count: row.get(5)?,
        blocker_count: row.get(6)?,
        checks,
        blockers: row.get(8)?,
        suggestions: row.get(9)?,
        duration_seconds: row.get(10)?,
        plan_complete: row.get::<_, i64>(11)? != 0,
        locale: row.get(12)?,
        created_at: row.get(13)?,
    })
}

pub fn list(store: &Store) -> Result<DrillPage, DomainError> {
    store
        .read(|conn| {
            let total: i64 =
                conn.query_row("SELECT count(*) FROM drill_runs", [], |row| row.get(0))?;
            let mut stmt = conn.prepare(
                "SELECT id, started_at, finished_at, result, platform_count, check_count,
                        blocker_count, checks_json, blockers, suggestions, duration_seconds,
                        plan_complete, locale, created_at
                 FROM drill_runs
                 ORDER BY created_at DESC, id DESC
                 LIMIT ?1",
            )?;
            let items = stmt
                .query_map([HISTORY_LIMIT], map_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(DrillPage { items, total })
        })
        .map_err(DomainError::from)
}

/// Counts used by the overview projection; returns (total, passed, last finished_at).
pub fn summary(conn: &rusqlite::Connection) -> rusqlite::Result<(i64, i64, String)> {
    let (total, passed): (i64, i64) = conn.query_row(
        "SELECT count(*), coalesce(sum(CASE WHEN result='passed' THEN 1 ELSE 0 END),0)
         FROM drill_runs",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let last: String = conn.query_row(
        "SELECT coalesce(max(finished_at),'') FROM drill_runs",
        [],
        |row| row.get(0),
    )?;
    Ok((total, passed, last))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open_in_memory(None).unwrap()
    }

    fn all_ok() -> Vec<DrillCheck> {
        DRILL_CHECKS
            .iter()
            .map(|id| DrillCheck {
                id: id.to_string(),
                ok: true,
                note: String::new(),
            })
            .collect()
    }

    fn input(checks: Vec<DrillCheck>) -> RecordInput {
        RecordInput {
            checks,
            blockers: String::new(),
            suggestions: String::new(),
            duration_seconds: Some(120),
            locale: None,
            scenario: None,
        }
    }

    #[test]
    fn passed_partial_and_blocked_are_derived_from_answers() {
        let mut partial = all_ok();
        partial[1].ok = false;
        partial[4].ok = false;
        assert_eq!(result_for(&partial), "partial");

        let mut blocked = all_ok();
        for check in &mut blocked {
            check.ok = false;
        }
        assert_eq!(result_for(&blocked), "blocked");
        assert_eq!(result_for(&all_ok()), "passed");
    }

    #[test]
    fn record_persists_answers_history_and_counts() {
        let store = store();
        // One asset with a platform, one without: two distinct platforms.
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO platforms (id, name, category) VALUES (10, '示例银行', 'finance')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO platforms (id, name, category) VALUES (11, '示例邮箱', 'account')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO digital_assets (platform_id, account_description, category, created_at, updated_at, status)
                     VALUES (10, '工资卡', 'financial', '2026-11-01T00:00:00+08:00', '2026-11-01T00:00:00+08:00', 'active')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO digital_assets (platform_id, account_description, category, created_at, updated_at, status)
                     VALUES (11, '旧邮箱', 'account', '2026-11-01T00:00:00+08:00', '2026-11-01T00:00:00+08:00', 'active')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();

        let mut answers = all_ok();
        answers[0].note = "工具包在下载目录".to_string();
        answers[2].ok = false;
        let run = record(
            &store,
            RecordInput {
                checks: answers,
                blockers: "找不到行驶证".to_string(),
                suggestions: "补一份证件清单".to_string(),
                duration_seconds: Some(300),
                locale: Some("zh-CN".to_string()),
                scenario: Some("hospital".to_string()),
            },
        )
        .unwrap();
        assert_eq!(run.result, "partial");
        assert_eq!(run.scenario, "hospital");
        assert_eq!(run.blocker_count, 1);
        assert_eq!(run.check_count, 6);
        assert_eq!(run.platform_count, 2);
        assert_eq!(run.duration_seconds, 300);
        assert!(!run.plan_complete, "no profile/heirs/trigger yet");
        assert_eq!(run.checks[0].note, "工具包在下载目录");
        assert_eq!(run.checks[0].id, "found_package");

        let page = list(&store).unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.items[0].id, run.id);
        assert_eq!(page.items[0].result, "partial");
        assert_eq!(page.items[0].scenario, "hospital");
        assert_eq!(page.items[0].checks.len(), 6);
    }

    #[test]
    fn record_marks_plan_complete_only_when_all_four_inputs_exist() {
        let store = store();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO platforms (id, name, category) VALUES (20, '家庭云盘', 'file')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO user_profile (id, full_name, created_at, updated_at)
                     VALUES (1, '林知远', '2026-11-01T00:00:00+08:00', '2026-11-01T00:00:00+08:00')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO heirs (name, relation, created_at, updated_at)
                     VALUES ('林若岚', '女儿', '2026-11-01T00:00:00+08:00', '2026-11-01T00:00:00+08:00')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO digital_assets (platform_id, account_description, category, created_at, updated_at, status)
                     VALUES (20, '家庭照片', 'file', '2026-11-01T00:00:00+08:00', '2026-11-01T00:00:00+08:00', 'active')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let first = record(&store, input(all_ok())).unwrap();
        assert!(!first.plan_complete, "trigger is still disabled");

        store
            .write(|conn| {
                conn.execute("UPDATE dms_config SET enabled=1 WHERE id=1", [])?;
                Ok(())
            })
            .unwrap();
        let second = record(&store, input(all_ok())).unwrap();
        assert!(second.plan_complete);
        assert_eq!(second.result, "passed");

        let page = list(&store).unwrap();
        assert_eq!(page.total, 2);
        assert_eq!(page.items[0].id, second.id, "newest drill first");
    }

    #[test]
    fn record_rejects_missing_duplicate_unknown_and_out_of_range_input() {
        let store = store();
        let mut missing = all_ok();
        missing.pop();
        assert!(record(&store, input(missing)).is_err());

        let mut duplicate = all_ok();
        duplicate[5].id = "found_package".to_string();
        assert!(record(&store, input(duplicate)).is_err());

        let mut unknown = all_ok();
        unknown[0].id = "other".to_string();
        assert!(record(&store, input(unknown)).is_err());

        let mut too_long = all_ok();
        too_long[0].note = "长".repeat(MAX_NOTE + 1);
        assert!(record(&store, input(too_long)).is_err());

        let mut bad_duration = input(all_ok());
        bad_duration.duration_seconds = Some(-1);
        assert!(record(&store, bad_duration).is_err());

        let mut bad_locale = input(all_ok());
        bad_locale.locale = Some("fr-FR".to_string());
        assert!(record(&store, bad_locale).is_err());

        let mut bad_scenario = input(all_ok());
        bad_scenario.scenario = Some("unknown_scene".to_string());
        assert!(record(&store, bad_scenario).is_err());

        let list = list(&store).unwrap();
        assert_eq!(list.total, 0, "rejected input must not write rows");
    }

    #[test]
    fn legacy_array_checks_read_back_as_general_scenario() {
        let store = store();
        let run = record(&store, input(all_ok())).unwrap();
        let legacy = serde_json::to_string(&run.checks).unwrap();
        store
            .write(|conn| {
                conn.execute(
                    "UPDATE drill_runs SET checks_json=?1 WHERE id=?2",
                    params![legacy, run.id],
                )?;
                Ok(())
            })
            .unwrap();
        let page = list(&store).unwrap();
        assert_eq!(page.items[0].scenario, "general");
        assert_eq!(page.items[0].checks.len(), 6);
    }

    #[test]
    fn submitted_check_order_is_normalised() {
        let store = store();
        let mut reversed = all_ok();
        reversed.reverse();
        let run = record(&store, input(reversed)).unwrap();
        let ids: Vec<&str> = run.checks.iter().map(|check| check.id.as_str()).collect();
        assert_eq!(ids, DRILL_CHECKS);
    }

    #[test]
    fn summary_counts_passed_and_last_time() {
        let store = store();
        let mut partial = all_ok();
        partial[0].ok = false;
        let first = record(&store, input(partial)).unwrap();
        let second = record(&store, input(all_ok())).unwrap();
        let (total, passed, last) = store.read(summary).unwrap();
        assert_eq!(total, 2);
        assert_eq!(passed, 1);
        assert!(last >= first.finished_at);
        assert!(last >= second.finished_at);
    }
}
