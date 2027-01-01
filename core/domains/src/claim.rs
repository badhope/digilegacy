//! Family claim case + one-asset-one-claim-pack.
//!
//! A claim pack turns an asset plus its matched policy into an executable
//! checklist: required documents, ordered steps, official links and risk
//! notes. Task progress for each asset lives in `app_settings` (`claim.case`)
//! so the existing schema stays at v22; every transition is also audited by
//! the application layer. Family updates from the zero-script handoff page are
//! authenticated by a per-link action secret that is embedded only in the
//! page HTML rendered after the optional passcode gate.

use std::collections::BTreeMap;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use digilegacy_store::Store;

use crate::assets::DomainError;
use crate::handoff;
use crate::policy::{self, Policy};

pub const CLAIM_KEY: &str = "claim.case";
pub const STATUSES: &[&str] = &["todo", "preparing", "in_progress", "done", "blocked"];
pub const MAX_ACTIVITY: usize = 60;
const MAX_NOTE: usize = 500;
const MAX_ASSIGNEE: usize = 80;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskState {
    #[serde(default = "default_status")]
    status: String,
    #[serde(default)]
    assignee: String,
    #[serde(default)]
    note: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    updated_by: String,
}

impl Default for TaskState {
    fn default() -> Self {
        Self {
            status: default_status(),
            assignee: String::new(),
            note: String::new(),
            updated_at: String::new(),
            updated_by: String::new(),
        }
    }
}

fn default_status() -> String {
    "todo".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Activity {
    at: String,
    by: String,
    asset_id: String,
    asset_name: String,
    status: String,
    note: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CaseState {
    #[serde(default)]
    tasks: BTreeMap<String, TaskState>,
    #[serde(default)]
    activity: Vec<Activity>,
}

struct AssetRow {
    id: i64,
    name: String,
    kind: String,
    platform: String,
    value: f64,
    beneficiary: String,
    beneficiary_contact: String,
    credential_location: String,
    note: String,
}

fn load_state_in(conn: &Connection) -> rusqlite::Result<CaseState> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key=?1",
            [CLAIM_KEY],
            |row| row.get(0),
        )
        .optional()?;
    let Some(raw) = raw else {
        return Ok(CaseState::default());
    };
    Ok(serde_json::from_str(&raw).unwrap_or_default())
}

fn save_state_in(conn: &Connection, state: &CaseState, at: &str) -> rusqlite::Result<()> {
    let value = serde_json::to_string(state).unwrap_or_else(|_| "{}".to_string());
    conn.execute(
        "INSERT INTO app_settings (key,value,updated_at) VALUES (?1,?2,?3)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
        params![CLAIM_KEY, value, at],
    )?;
    Ok(())
}

fn assets_in(conn: &Connection) -> rusqlite::Result<Vec<AssetRow>> {
    let mut stmt = conn.prepare(
        "SELECT a.id,
                coalesce(nullif(a.account_description,''), nullif(a.account_identifier,''), '未命名资产'),
                a.category, coalesce(p.name,''), coalesce(a.estimated_value,0),
                coalesce(a.heir_name,''), coalesce(a.heir_contact,''),
                coalesce(a.credential_location,''), coalesce(a.notes,'')
         FROM digital_assets a LEFT JOIN platforms p ON p.id=a.platform_id
         WHERE a.status='active' ORDER BY a.category, a.id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(AssetRow {
            id: r.get(0)?,
            name: r.get(1)?,
            kind: r.get(2)?,
            platform: r.get(3)?,
            value: r.get(4)?,
            beneficiary: r.get(5)?,
            beneficiary_contact: r.get(6)?,
            credential_location: r.get(7)?,
            note: r.get(8)?,
        })
    })?;
    rows.collect()
}

fn split_list(raw: &str) -> Vec<String> {
    raw.split(['、', '；', ';', '\n'])
        .map(|part| part.trim().trim_end_matches('。').trim())
        .filter(|part| !part.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn split_steps(raw: &str) -> Vec<String> {
    let mut steps: Vec<String> = raw
        .split(['；', ';', '\n'])
        .map(|part| part.trim().trim_end_matches('。').trim())
        .filter(|part| !part.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    if steps.len() == 1 && steps[0].chars().count() > 70 {
        // Long policy narratives get a gentler split on Chinese full stops.
        steps = steps[0]
            .split('。')
            .map(|part| part.trim().to_string())
            .filter(|part| !part.is_empty())
            .collect();
    }
    steps.truncate(8);
    steps
}

fn policy_for<'a>(asset: &AssetRow, policies: &'a [Policy]) -> Option<&'a Policy> {
    let platform = asset.platform.trim().to_lowercase();
    let name = asset.name.trim().to_lowercase();
    if !platform.is_empty() {
        if let Some(p) = policies
            .iter()
            .find(|p| p.name.trim().to_lowercase() == platform)
        {
            return Some(p);
        }
    }
    if !name.is_empty() {
        if let Some(p) = policies
            .iter()
            .find(|p| p.name.trim().to_lowercase() == name)
        {
            return Some(p);
        }
    }
    // Longest policy name contained in the asset name/platform wins, so
    // "招商银行" beats a generic "银行" row when both exist.
    let mut best: Option<(&Policy, usize)> = None;
    for p in policies {
        let pn = p.name.trim();
        if pn.is_empty() {
            continue;
        }
        let lower = pn.to_lowercase();
        if (name.contains(&lower) || platform.contains(&lower))
            && best
                .map(|(_, len)| pn.chars().count() > len)
                .unwrap_or(true)
        {
            best = Some((p, pn.chars().count()));
        }
    }
    best.map(|(p, _)| p)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Pack {
    has_policy: bool,
    policy_name: String,
    policy_name_en: String,
    policy_status: String,
    policy_source_url: String,
    policy_provenance_note: String,
    required_documents: Vec<String>,
    process_steps: Vec<String>,
    estimated_time: String,
    difficulty: String,
    risk_warnings: String,
    notes: String,
    inheritance_form_url: String,
}

fn build_pack(asset: &AssetRow, policies: &[Policy]) -> Pack {
    let Some(p) = policy_for(asset, policies) else {
        return Pack {
            has_policy: false,
            policy_name: String::new(),
            policy_name_en: String::new(),
            policy_status: "missing".to_string(),
            policy_source_url: String::new(),
            policy_provenance_note: String::new(),
            required_documents: Vec::new(),
            process_steps: vec![
                "先查看该平台官方帮助中心/客服的继承或账号找回入口，再按官方要求准备材料。"
                    .to_string(),
                "将本次沟通的工单号、材料清单与办理进度记录在本页备注里。".to_string(),
            ],
            estimated_time: String::new(),
            difficulty: String::new(),
            risk_warnings: String::new(),
            notes: String::new(),
            inheritance_form_url: String::new(),
        };
    };
    let mut docs = split_list(&p.required_documents);
    let mut steps = split_steps(&p.process_description);
    if steps.is_empty() {
        steps.push("按平台官方指引联系客服并提交继承/找回申请。".to_string());
    }
    if docs.is_empty() {
        docs.push("以平台官方最新要求为准，先向客服确认材料清单。".to_string());
    }
    let status = if p.provenance.status == "verified" {
        "verified"
    } else {
        "unverified"
    };
    Pack {
        has_policy: true,
        policy_name: p.name.clone(),
        policy_name_en: p.name_en.clone(),
        policy_status: status.to_string(),
        policy_source_url: p.official_policy_url.clone(),
        policy_provenance_note: if status == "verified" {
            p.provenance.note.clone()
        } else {
            "该政策条目尚未经人工核实，请以平台最新官方要求为准。".to_string()
        },
        required_documents: docs,
        process_steps: steps,
        estimated_time: p.estimated_time_days.clone(),
        difficulty: p.estimated_difficulty.clone(),
        risk_warnings: p.risk_warnings.clone(),
        notes: p.notes.clone(),
        inheritance_form_url: p.inheritance_form_url.clone(),
    }
}

fn case_json_in(conn: &Connection, policies: &[Policy]) -> rusqlite::Result<Value> {
    let assets = assets_in(conn)?;
    let state = load_state_in(conn)?;
    let stage: i64 = conn
        .query_row(
            "SELECT coalesce(trigger_stage,0) FROM dms_config WHERE id=1",
            [],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(0);
    let mut tasks = Vec::with_capacity(assets.len());
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for status in STATUSES {
        counts.insert((*status).to_string(), 0_i64);
    }
    let mut latest = String::new();
    for asset in &assets {
        let key = asset.id.to_string();
        let task = state.tasks.get(&key).cloned().unwrap_or_default();
        let status = if STATUSES.contains(&task.status.as_str()) {
            task.status.clone()
        } else {
            "todo".to_string()
        };
        *counts.entry(status.clone()).or_insert(0) += 1;
        if task.updated_at > latest {
            latest = task.updated_at.clone();
        }
        let pack = build_pack(asset, policies);
        tasks.push(json!({
            "assetId": key,
            "assetName": asset.name,
            "kind": asset.kind,
            "platform": asset.platform,
            "estimatedValue": if asset.value == 0.0 { String::new() } else { format!("{:.2}", asset.value) },
            "beneficiary": asset.beneficiary,
            "beneficiaryContact": asset.beneficiary_contact,
            "credentialLocation": asset.credential_location,
            "assetNote": asset.note,
            "status": status,
            "assignee": task.assignee,
            "note": task.note,
            "updatedAt": task.updated_at,
            "updatedBy": task.updated_by,
            "pack": pack,
        }));
    }
    let total = assets.len() as i64;
    let done = *counts.get("done").unwrap_or(&0);
    let status = if total == 0 {
        "empty"
    } else if stage >= 4 {
        "active"
    } else {
        "preparing"
    };
    let release_state: String = conn
        .query_row(
            "SELECT coalesce(json_extract(value,'$.state'),'idle') FROM app_settings WHERE key='release.policy'",
            [],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or_else(|| "idle".to_string());
    let mut activity: Vec<&Activity> = state.activity.iter().collect();
    activity.reverse();
    activity.truncate(20);
    Ok(json!({
        "status": status,
        "released": stage >= 4,
        "releaseState": release_state,
        "total": total,
        "done": done,
        "counts": {
            "todo": counts.get("todo").copied().unwrap_or(0),
            "preparing": counts.get("preparing").copied().unwrap_or(0),
            "inProgress": counts.get("in_progress").copied().unwrap_or(0),
            "done": counts.get("done").copied().unwrap_or(0),
            "blocked": counts.get("blocked").copied().unwrap_or(0),
        },
        "updatedAt": latest,
        "tasks": tasks,
        "activity": activity,
    }))
}

/// Full owner/executor claim case view: all active assets with packs + tasks.
pub fn case_view(store: &Store) -> Result<Value, DomainError> {
    let policies = policy::all(store)?;
    store
        .read(|conn| case_json_in(conn, &policies))
        .map_err(DomainError::from)
}

/// Load the task map (assetId → task) for server-rendered handoff pages.
pub fn task_map(store: &Store) -> Result<BTreeMap<String, Value>, DomainError> {
    let case = case_view(store)?;
    let mut map = BTreeMap::new();
    if let Some(tasks) = case.get("tasks").and_then(Value::as_array) {
        for task in tasks {
            if let Some(id) = task.get("assetId").and_then(Value::as_str) {
                map.insert(id.to_string(), task.clone());
            }
        }
    }
    Ok(map)
}

pub fn valid_status(status: &str) -> bool {
    STATUSES.contains(&status)
}

fn clean_text(value: &str, max: usize, field: &str) -> Result<String, DomainError> {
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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInput {
    pub id: String,
    pub status: String,
    #[serde(default)]
    pub assignee: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Update one claim task. Used by the owner console and, via
/// `family_update`, by the zero-script family page.
pub fn update_task(store: &Store, input: &UpdateInput, by: &str) -> Result<Value, DomainError> {
    if !valid_status(&input.status) {
        return Err(DomainError::Invalid(
            "认领状态必须是 todo/preparing/in_progress/done/blocked".to_string(),
        ));
    }
    let asset_id: i64 = input
        .id
        .trim()
        .parse()
        .map_err(|_| DomainError::Invalid("资产 ID 无效".to_string()))?;
    let assignee = input
        .assignee
        .as_deref()
        .map(|v| clean_text(v, MAX_ASSIGNEE, "负责人"))
        .transpose()?;
    let note = input
        .note
        .as_deref()
        .map(|v| clean_text(v, MAX_NOTE, "办理备注"))
        .transpose()?;
    let now = Utc::now().to_rfc3339();
    let policies = policy::all(store)?;
    store
        .write(|conn| {
            let tx = conn.transaction()?;
            let asset = assets_in(&tx)?
                .into_iter()
                .find(|a| a.id == asset_id)
                .ok_or_else(|| rusqlite::Error::QueryReturnedNoRows)?;
            let mut state = load_state_in(&tx)?;
            let key = asset_id.to_string();
            let entry = state.tasks.entry(key.clone()).or_default();
            entry.status = input.status.clone();
            if let Some(value) = &assignee {
                entry.assignee = value.clone();
            }
            if let Some(value) = &note {
                entry.note = value.clone();
            }
            entry.updated_at = now.clone();
            entry.updated_by = by.to_string();
            state.activity.push(Activity {
                at: now.clone(),
                by: by.to_string(),
                asset_id: key,
                asset_name: asset.name,
                status: input.status.clone(),
                note: note.clone().unwrap_or_default(),
            });
            if state.activity.len() > MAX_ACTIVITY {
                let skip = state.activity.len() - MAX_ACTIVITY;
                state.activity.drain(0..skip);
            }
            save_state_in(&tx, &state, &now)?;
            let json = case_json_in(&tx, &policies)?;
            tx.commit()?;
            Ok(json)
        })
        .map_err(|error| match error {
            digilegacy_store::StoreError::Sql(rusqlite::Error::QueryReturnedNoRows) => {
                DomainError::NotFound(format!("资产 {asset_id} 不存在"))
            }
            other => DomainError::from(other),
        })
}

/// Per-link action secret embedded only in the rendered family page. It lets
/// zero-script forms keep working after the passcode gate without putting the
/// owner passcode in the HTML.
pub fn ensure_family_secret(store: &Store, link_id: i64) -> Result<String, DomainError> {
    let key = format!("claim.action.{link_id}");
    store
        .write(|conn| {
            if let Some(existing) = conn
                .query_row(
                    "SELECT value FROM app_settings WHERE key=?1",
                    [&key],
                    |row| row.get::<_, String>(0),
                )
                .optional()?
            {
                if !existing.is_empty() {
                    return Ok(existing);
                }
            }
            let secret = handoff::generate_token();
            conn.execute(
                "INSERT INTO app_settings (key,value,updated_at) VALUES (?1,?2,?3)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
                params![key, secret, Utc::now().to_rfc3339()],
            )?;
            Ok(secret)
        })
        .map_err(DomainError::from)
}

/// Remove every per-link claim action secret. Called whenever the family
/// passcode changes, so pages rendered under the old gate stop accepting updates.
pub fn clear_family_secrets(conn: &Connection) -> rusqlite::Result<usize> {
    conn.execute(
        "DELETE FROM app_settings WHERE key LIKE 'claim.action.%'",
        [],
    )
}

fn secret_matches(store: &Store, link_id: i64, secret: &str) -> Result<bool, DomainError> {
    let key = format!("claim.action.{link_id}");
    let expected: Option<String> = store
        .read(|conn| {
            conn.query_row(
                "SELECT value FROM app_settings WHERE key=?1",
                [&key],
                |row| row.get(0),
            )
            .optional()
        })
        .map_err(DomainError::from)?;
    let Some(expected) = expected else {
        return Ok(false);
    };
    if expected.len() != secret.len() {
        return Ok(false);
    }
    let matched = expected
        .bytes()
        .zip(secret.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0;
    Ok(matched && !secret.is_empty())
}

/// Update a claim task from the family handoff page. `secret` must be the
/// per-link action secret included in the page rendered after passcode check.
pub fn family_update(
    store: &Store,
    link_id: i64,
    secret: &str,
    asset_id: &str,
    status: &str,
    note: &str,
) -> Result<Value, DomainError> {
    if !secret_matches(store, link_id, secret)? {
        return Err(DomainError::Conflict(
            "页面已过期，请重新打开领取链接并确认口令".to_string(),
        ));
    }
    update_task(
        store,
        &UpdateInput {
            id: asset_id.to_string(),
            status: status.to_string(),
            assignee: None,
            note: Some(note.to_string()),
        },
        "family",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use digilegacy_store::Store;

    fn seed_asset(store: &Store, name: &str, platform: &str) {
        policy::seed_if_empty(store).unwrap();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO platforms (name, category)
                     VALUES (?1,'支付金融')",
                    [platform],
                )?;
                let pid = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO digital_assets (platform_id, account_description, account_identifier, category, estimated_value, heir_name, heir_contact, credential_location, notes, created_at, updated_at, status)
                     VALUES (?1,?2,'acct-1','account',100.0,'林晓梅','xiaomei@example.com','书房保险柜','测试备注','now','now','active')",
                    params![pid, name],
                )?;
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn claim_case_builds_pack_docs_and_steps_from_policy() {
        let store = Store::open_in_memory(None).unwrap();
        seed_asset(&store, "支付宝余额", "支付宝");
        let case = case_view(&store).unwrap();
        assert_eq!(case["total"], 1);
        assert_eq!(case["status"], "preparing");
        let task = &case["tasks"][0];
        assert_eq!(task["status"], "todo");
        assert_eq!(task["pack"]["hasPolicy"], true);
        assert_eq!(task["pack"]["policyName"], "支付宝");
        assert!(!task["pack"]["requiredDocuments"]
            .as_array()
            .unwrap()
            .is_empty());
        assert!(!task["pack"]["processSteps"].as_array().unwrap().is_empty());
    }

    #[test]
    fn task_update_persists_and_validates() {
        let store = Store::open_in_memory(None).unwrap();
        seed_asset(&store, "支付宝余额", "支付宝");
        let updated = update_task(
            &store,
            &UpdateInput {
                id: "1".to_string(),
                status: "in_progress".to_string(),
                assignee: Some("林晓梅".to_string()),
                note: Some("已联系客服，等待材料清单".to_string()),
            },
            "owner",
        )
        .unwrap();
        assert_eq!(updated["counts"]["inProgress"], 1);
        assert_eq!(updated["tasks"][0]["assignee"], "林晓梅");
        assert_eq!(updated["activity"].as_array().unwrap().len(), 1);
        assert!(matches!(
            update_task(
                &store,
                &UpdateInput {
                    id: "1".to_string(),
                    status: "flying".to_string(),
                    assignee: None,
                    note: None,
                },
                "owner",
            ),
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            update_task(
                &store,
                &UpdateInput {
                    id: "999".to_string(),
                    status: "done".to_string(),
                    assignee: None,
                    note: None,
                },
                "owner",
            ),
            Err(DomainError::NotFound(_))
        ));
    }

    #[test]
    fn family_secret_is_required_for_family_updates() {
        let store = Store::open_in_memory(None).unwrap();
        seed_asset(&store, "支付宝余额", "支付宝");
        let secret = ensure_family_secret(&store, 7).unwrap();
        assert_eq!(secret, ensure_family_secret(&store, 7).unwrap());
        let ok = family_update(&store, 7, &secret, "1", "done", "已到账").unwrap();
        assert_eq!(ok["counts"]["done"], 1);
        assert_eq!(ok["tasks"][0]["updatedBy"], "family");
        assert!(matches!(
            family_update(&store, 7, "wrong", "1", "done", "x"),
            Err(DomainError::Conflict(_))
        ));
    }
}
