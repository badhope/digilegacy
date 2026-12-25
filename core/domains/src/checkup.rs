//! Deterministic handoff checkup: reads the real vault records and scores how
//! ready they are to be handed to a family. No data leaves the device; the
//! report is a pure projection of stored assets, heirs and drills.

use chrono::Utc;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::{json, Value};

use digilegacy_store::Store;

use crate::assets::DomainError;

const MAX_FIX_STEPS: usize = 5;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixStep {
    pub finding_id: String,
    pub label: String,
    pub tool: String,
    pub args: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: String,
    pub severity: String,
    pub category: String,
    pub title: String,
    pub detail: String,
    pub suggestion: String,
    pub target_type: String,
    pub target_id: String,
    pub target_name: String,
    pub auto_fixable: bool,
    pub fix_label: String,
    pub action_route: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckupReport {
    pub score: i64,
    pub grade: String,
    pub summary: String,
    pub checked_at: String,
    pub assets_scanned: i64,
    pub assets_ready: i64,
    pub heirs_total: i64,
    pub heirs_ready: i64,
    pub critical_count: i64,
    pub warning_count: i64,
    pub info_count: i64,
    pub findings: Vec<Finding>,
    pub fix_steps: Vec<FixStep>,
}

struct AssetRow {
    id: i64,
    name: String,
    kind: String,
    beneficiary: String,
    credential_location: String,
}

struct HeirRow {
    id: i64,
    name: String,
    email: String,
    is_executor: bool,
}

fn trim(value: &str) -> String {
    value.trim().to_string()
}

fn read_assets(conn: &Connection) -> rusqlite::Result<Vec<AssetRow>> {
    let mut stmt = conn.prepare(
        "SELECT a.id,
                coalesce(nullif(a.account_description,''), nullif(a.account_identifier,''), '未命名资产'),
                a.category,
                coalesce(a.heir_name,''), coalesce(a.credential_location,'')
         FROM digital_assets a
         WHERE a.status='active'
         ORDER BY a.estimated_value DESC, a.id ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(AssetRow {
            id: row.get(0)?,
            name: row.get(1)?,
            kind: row.get(2)?,
            beneficiary: row.get(3)?,
            credential_location: row.get(4)?,
        })
    })?;
    rows.collect()
}

fn read_heirs(conn: &Connection) -> rusqlite::Result<Vec<HeirRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, coalesce(email,''), is_executor != 0
         FROM heirs ORDER BY is_executor DESC, sort_order ASC, id ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(HeirRow {
            id: row.get(0)?,
            name: row.get(1)?,
            email: row.get(2)?,
            is_executor: row.get(3)?,
        })
    })?;
    rows.collect()
}

fn grade_for(score: i64) -> &'static str {
    if score >= 85 {
        "交接就绪"
    } else if score >= 60 {
        "基本稳妥"
    } else {
        "需要完善"
    }
}

struct Draft {
    finding: Finding,
    fix: Option<FixStep>,
}

pub fn run(store: &Store) -> Result<CheckupReport, DomainError> {
    let (holder, assets, heirs, drills_total) = store
        .read(|conn| {
            let holder: String = conn
                .query_row(
                    "SELECT coalesce(full_name,'') FROM user_profile WHERE id=1",
                    [],
                    |row| row.get(0),
                )
                .unwrap_or_default();
            let drills_total: i64 =
                conn.query_row("SELECT count(*) FROM drill_runs", [], |row| row.get(0))?;
            Ok((
                holder.trim().to_string(),
                read_assets(conn)?,
                read_heirs(conn)?,
                drills_total,
            ))
        })
        .map_err(DomainError::from)?;

    let executor = heirs
        .iter()
        .find(|heir| heir.is_executor && !heir.name.trim().is_empty())
        .or_else(|| heirs.iter().find(|heir| !heir.name.trim().is_empty()));

    let mut drafts: Vec<Draft> = Vec::new();

    if holder.is_empty() {
        drafts.push(Draft {
            finding: Finding {
                id: "profile-name".to_string(),
                severity: "critical".to_string(),
                category: "profile".to_string(),
                title: "尚未填写持有人姓名".to_string(),
                detail: "交接文件与家人领取页都会以持有人称呼命名，缺少姓名会让家人难以确认来源。"
                    .to_string(),
                suggestion: "在规划页填写持有人姓名。".to_string(),
                target_type: "profile".to_string(),
                target_id: "1".to_string(),
                target_name: String::new(),
                auto_fixable: false,
                fix_label: String::new(),
                action_route: "/planning".to_string(),
            },
            fix: None,
        });
    }

    if assets.is_empty() {
        drafts.push(Draft {
            finding: Finding {
                id: "assets-empty".to_string(),
                severity: "critical".to_string(),
                category: "assets".to_string(),
                title: "尚未登记任何数字资产".to_string(),
                detail: "没有资产清单，触发链启动后家人看到的将是一张空表。".to_string(),
                suggestion: "先添加最常用的邮箱、支付账户与云端资料，不必一次登记完整。"
                    .to_string(),
                target_type: "assets".to_string(),
                target_id: String::new(),
                target_name: String::new(),
                auto_fixable: false,
                fix_label: String::new(),
                action_route: "/assets".to_string(),
            },
            fix: None,
        });
    }

    if heirs.is_empty() {
        drafts.push(Draft {
            finding: Finding {
                id: "heirs-empty".to_string(),
                severity: "critical".to_string(),
                category: "heirs".to_string(),
                title: "尚未指定继承人".to_string(),
                detail: "没有继承人，触发链无法把领取链接送达家人。".to_string(),
                suggestion: "在规划页指定主要执行人与其他继承人，并填写接收邮箱。".to_string(),
                target_type: "heirs".to_string(),
                target_id: String::new(),
                target_name: String::new(),
                auto_fixable: false,
                fix_label: String::new(),
                action_route: "/planning".to_string(),
            },
            fix: None,
        });
    }

    for asset in &assets {
        let beneficiary = trim(&asset.beneficiary);
        if beneficiary.is_empty() {
            let fixable = executor
                .map(|heir| !trim(&heir.name).is_empty() && !trim(&heir.email).is_empty())
                .unwrap_or(false);
            let (fix, fix_label) = if fixable {
                let heir = executor.unwrap();
                let contact = trim(&heir.email);
                let mut args = serde_json::Map::new();
                args.insert("id".to_string(), json!(asset.id.to_string()));
                args.insert("name".to_string(), json!(asset.name));
                args.insert("kind".to_string(), json!(asset.kind));
                args.insert("beneficiary".to_string(), json!(heir.name.trim()));
                args.insert("beneficiaryContact".to_string(), json!(contact));
                (
                    Some(FixStep {
                        finding_id: format!("asset-beneficiary-{}", asset.id),
                        label: format!("按主要执行人补全「{}」的受益人", asset.name),
                        tool: "assets.update".to_string(),
                        args: Value::Object(args),
                    }),
                    format!("请 Agent 按主要执行人{}补全", heir.name.trim()),
                )
            } else {
                (None, String::new())
            };
            drafts.push(Draft {
                finding: Finding {
                    id: format!("asset-beneficiary-{}", asset.id),
                    severity: "warning".to_string(),
                    category: "asset".to_string(),
                    title: format!("「{}」未指定受益人", asset.name),
                    detail: "发生交付时，家人无法确认这项资产应由谁接手。".to_string(),
                    suggestion: if fixable {
                        format!(
                            "可由 Agent 按主要执行人「{}」补全受益人姓名与联系方式，写入前需要你审批。",
                            executor.map(|heir| heir.name.trim()).unwrap_or("")
                        )
                    } else {
                        "在资产详情中手写受益人；若没有可用继承人，请先完善规划。".to_string()
                    },
                    target_type: "asset".to_string(),
                    target_id: asset.id.to_string(),
                    target_name: asset.name.clone(),
                    auto_fixable: fixable,
                    fix_label,
                    action_route: format!("/assets/{}", asset.id),
                },
                fix,
            });
        }
        if trim(&asset.credential_location).is_empty() {
            drafts.push(Draft {
                finding: Finding {
                    id: format!("asset-credential-{}", asset.id),
                    severity: "warning".to_string(),
                    category: "asset".to_string(),
                    title: format!("「{}」未注明凭据位置", asset.name),
                    detail: "家人知道这项资产存在，但不知道密码、恢复码或关键设备放在哪里。"
                        .to_string(),
                    suggestion:
                        "在资产详情补充存放位置（只写位置，不写密码本身），或上传加密凭据附件。"
                            .to_string(),
                    target_type: "asset".to_string(),
                    target_id: asset.id.to_string(),
                    target_name: asset.name.clone(),
                    auto_fixable: false,
                    fix_label: String::new(),
                    action_route: format!("/assets/{}", asset.id),
                },
                fix: None,
            });
        }
    }

    for heir in &heirs {
        if trim(&heir.email).is_empty() {
            drafts.push(Draft {
                finding: Finding {
                    id: format!("heir-email-{}", heir.id),
                    severity: "warning".to_string(),
                    category: "heir".to_string(),
                    title: format!("继承人「{}」缺少邮箱", heir.name.trim()),
                    detail: "触发后无法直接通知这位家人；家人领取链接需要由其他继承人转达。"
                        .to_string(),
                    suggestion: "在规划页补充接收邮箱；这是家人能否独立打开领取页的关键一环。"
                        .to_string(),
                    target_type: "heir".to_string(),
                    target_id: heir.id.to_string(),
                    target_name: heir.name.trim().to_string(),
                    auto_fixable: false,
                    fix_label: String::new(),
                    action_route: "/planning".to_string(),
                },
                fix: None,
            });
        }
    }

    if drills_total == 0 {
        drafts.push(Draft {
            finding: Finding {
                id: "drill-none".to_string(),
                severity: "info".to_string(),
                category: "drill".to_string(),
                title: "还没有完成一次交接演练".to_string(),
                detail: "演练能让家人提前知道从哪里进入领取页、需要准备什么材料。".to_string(),
                suggestion: "在交付页完成一次三步演练，记录演练结果。".to_string(),
                target_type: "drill".to_string(),
                target_id: String::new(),
                target_name: String::new(),
                auto_fixable: false,
                fix_label: String::new(),
                action_route: "/deliverables#drill".to_string(),
            },
            fix: None,
        });
    }

    let ai_ready = executor
        .map(|heir| !trim(&heir.name).is_empty() && !trim(&heir.email).is_empty())
        .unwrap_or(false);

    let mut fix_steps = Vec::new();
    let mut findings = Vec::new();
    for mut draft in drafts {
        if let Some(fix) = draft.fix.take() {
            if fix_steps.len() < MAX_FIX_STEPS && ai_ready {
                fix_steps.push(fix);
            } else {
                draft.finding.auto_fixable = false;
                draft.finding.fix_label.clear();
            }
        }
        findings.push(draft.finding);
    }

    let severity_weight = |severity: &str| match severity {
        "critical" => 25,
        "warning" => 8,
        _ => 3,
    };
    let deductions: i64 = findings.iter().map(|f| severity_weight(&f.severity)).sum();
    let score = (100 - deductions).clamp(0, 100);
    let critical_count = findings.iter().filter(|f| f.severity == "critical").count() as i64;
    let warning_count = findings.iter().filter(|f| f.severity == "warning").count() as i64;
    let info_count = findings.iter().filter(|f| f.severity == "info").count() as i64;
    let assets_ready = assets
        .iter()
        .filter(|asset| {
            !trim(&asset.beneficiary).is_empty() && !trim(&asset.credential_location).is_empty()
        })
        .count() as i64;
    let heirs_ready = heirs
        .iter()
        .filter(|heir| !trim(&heir.email).is_empty())
        .count() as i64;
    let summarized = format!(
        "{} 项资产中 {} 项资料完整；发现 {} 个待完善点，其中 {} 项可由 Agent 在你审批后修复。",
        assets.len(),
        assets_ready,
        findings.len(),
        fix_steps.len()
    );
    Ok(CheckupReport {
        score,
        grade: grade_for(score).to_string(),
        summary: summarized,
        checked_at: Utc::now().to_rfc3339(),
        assets_scanned: assets.len() as i64,
        assets_ready,
        heirs_total: heirs.len() as i64,
        heirs_ready,
        critical_count,
        warning_count,
        info_count,
        findings,
        fix_steps,
    })
}
