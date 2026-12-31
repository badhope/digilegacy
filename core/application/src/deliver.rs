//! DOM-05 deliverable export: real HTML files for report/checklist/legal/toolkit.
//!
//! Rendering is synchronous and bounded by the local dataset. The job row is
//! durable so the HTTP download route can resolve the file later. Every file
//! is written below one export root and re-checked before download.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Utc;
use digilegacy_domains::claim;
use digilegacy_domains::policy::{self, Policy};
use digilegacy_foundation::PlatformError;
use digilegacy_render::{escape_html, render_page};
use digilegacy_store::Store;
use rusqlite::OptionalExtension;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

static JOB_COUNTER: AtomicU64 = AtomicU64::new(0);

const LEGAL_JSON: &str = include_str!("../../../content/legal/templates.json");

#[derive(Debug, Deserialize)]
struct LegalTemplate {
    id: String,
    title: String,
    summary: String,
    sections: Vec<String>,
}

struct AssetLine {
    name: String,
    kind: String,
    platform: String,
    value: String,
    note: String,
    policy: Option<Policy>,
}

struct ExportData {
    holder: String,
    holder_updated: String,
    heirs: Vec<(String, String, bool)>,
    assets: Vec<AssetLine>,
}

struct Labels {
    title: &'static str,
    holder: &'static str,
    heirs: &'static str,
    assets: &'static str,
    documents: &'static str,
    process: &'static str,
    risk: &'static str,
    source: &'static str,
    no_policy: &'static str,
    unmatched: &'static str,
    unmatched_note: &'static str,
    generated: &'static str,
    provenance: &'static str,
    executor: &'static str,
}

fn labels(locale: &str) -> Labels {
    if locale == "en-US" {
        Labels {
            title: "Digital legacy report",
            holder: "Holder",
            heirs: "Heirs",
            assets: "Assets",
            documents: "Required documents",
            process: "Process",
            risk: "Risk notes",
            source: "Source",
            no_policy: "No policy entry found for this platform.",
            unmatched: "Assets without a matching policy (no legal template generated):",
            unmatched_note: "No process is available yet; add a platform policy or approve a policy candidate first.",
            generated: "Generated",
            provenance:
                "Policy status is shown as recorded. Unverified entries are not official advice.",
            executor: "Executor",
        }
    } else {
        Labels {
            title: "数字遗产报告",
            holder: "持有人",
            heirs: "继承人",
            assets: "资产",
            documents: "所需材料",
            process: "办理流程",
            risk: "风险提示",
            source: "来源",
            no_policy: "该平台尚未收录政策条目。",
            unmatched: "以下资产未匹配政策，未生成对应法律模板：",
            unmatched_note: "暂未生成办理流程；请先在政策库补充平台政策，或完成候选审核。",
            generated: "生成时间",
            provenance: "政策状态按实际记录展示；未核实条目不代表官方口径。",
            executor: "执行人",
        }
    }
}

fn export_dir(store: &Store) -> PathBuf {
    if let Ok(path) = std::env::var("DIGILEGACY_EXPORTS") {
        return PathBuf::from(path);
    }
    let parent = store.path().parent().unwrap_or_else(|| Path::new("."));
    parent.join("exports")
}

fn collect(store: &Store) -> Result<ExportData, PlatformError> {
    let policies: HashMap<String, Policy> = policy::all(store)
        .map_err(|e| PlatformError::new("INTERNAL", e.to_string()))?
        .into_iter()
        .map(|p| (p.name.to_lowercase(), p))
        .collect();

    let ((holder, updated), heirs, assets) = store
        .read(|conn| {
            let holder: (String, String) = conn
                .query_row(
                    "SELECT coalesce(full_name,''), coalesce(updated_at,'') FROM user_profile WHERE id=1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap_or_default();
            let mut heir_stmt = conn.prepare(
                "SELECT name, coalesce(relation,''), is_executor FROM heirs ORDER BY sort_order, id",
            )?;
            let heirs = heir_stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)? != 0,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut asset_stmt = conn.prepare(
                "SELECT coalesce(nullif(a.account_description,''), nullif(a.account_identifier,''), '未命名资产'),
                        a.category, coalesce(p.name,''), a.estimated_value, coalesce(a.notes,'')
                 FROM digital_assets a LEFT JOIN platforms p ON p.id=a.platform_id
                 WHERE a.status='active' ORDER BY a.category, a.id",
            )?;
            let assets = asset_stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, f64>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok((holder, heirs, assets))
        })
        .map_err(|e| PlatformError::new("INTERNAL", e.to_string()))?;

    let assets = assets
        .into_iter()
        .map(|(name, kind, platform, value, note)| AssetLine {
            policy: policies.get(&platform.to_lowercase()).cloned(),
            name,
            kind,
            platform,
            value: if value == 0.0 {
                String::new()
            } else {
                format!("{value:.2}")
            },
            note,
        })
        .collect();

    Ok(ExportData {
        holder,
        holder_updated: updated,
        heirs,
        assets,
    })
}

fn policy_block(policy: &Policy, labels: &Labels) -> String {
    format!(
        "<div class=\"card\"><h3>{}</h3><p class=\"muted\">{} · {} · {}</p><p><b>{}</b> {}</p><p><b>{}</b> {}</p><p><b>{}</b> {}</p><p class=\"mono\">{}</p>",
        escape_html(&policy.name),
        escape_html(&policy.category),
        escape_html(&policy.estimated_difficulty),
        escape_html(&policy.estimated_time_days),
        labels.documents,
        escape_html(&policy.required_documents),
        labels.process,
        escape_html(&policy.process_description),
        labels.risk,
        escape_html(&policy.risk_warnings),
        labels.source,
    ) + &format!(
        "<p class=\"mono\">{} {}</p></div>",
        escape_html(&policy.provenance.status),
        escape_html(&policy.provenance.source_url)
    )
}

fn build_body(
    kind: &str,
    locale: &str,
    data: &ExportData,
) -> Result<(String, String), PlatformError> {
    let labels = labels(locale);
    let date = Utc::now().to_rfc3339();
    let title = format!("{} · {}", labels.title, kind);
    let mut body = format!(
        "<h1>{}</h1><p class=\"muted\">{} · {}</p>",
        escape_html(labels.title),
        escape_html(labels.title),
        escape_html(&date)
    );

    match kind {
        "report" => {
            body.push_str(&format!(
                "<h2>{}</h2><p>{}</p><p class=\"mono\">{}</p><h2>{}</h2><ul>",
                labels.holder,
                escape_html(if data.holder.is_empty() {
                    "—"
                } else {
                    &data.holder
                }),
                escape_html(&data.holder_updated),
                labels.heirs
            ));
            for (name, relation, executor) in &data.heirs {
                body.push_str(&format!(
                    "<li>{} · {}{}</li>",
                    escape_html(name),
                    escape_html(relation),
                    if *executor {
                        format!(" · {}", labels.executor)
                    } else {
                        String::new()
                    }
                ));
            }
            body.push_str(&format!("</ul><h2>{}</h2>", labels.assets));
            for asset in &data.assets {
                body.push_str(&format!(
                    "<div class=\"card\"><h3>{}</h3><p class=\"muted\">{} · {} · {}</p><p>{}</p>",
                    escape_html(&asset.name),
                    escape_html(&asset_kind_label(&asset.kind, locale)),
                    escape_html(&asset.platform),
                    escape_html(&asset.value),
                    escape_html(&asset.note),
                ));
                if let Some(policy) = &asset.policy {
                    body.push_str(&policy_block(policy, &labels));
                    body.push_str("</div>");
                } else {
                    body.push_str(&format!(
                        "<p class=\"muted\">{}</p></div>",
                        labels.no_policy
                    ));
                }
            }
        }
        "checklist" => {
            body.push_str(&format!("<h2>{}</h2>", labels.documents));
            for asset in &data.assets {
                body.push_str(&format!(
                    "<div class=\"card\"><h3>☐ {}</h3><p class=\"muted\">{} · {}</p>",
                    escape_html(&asset.name),
                    escape_html(
                        asset
                            .policy
                            .as_ref()
                            .map(|p| p.name.as_str())
                            .unwrap_or(&asset.platform)
                    ),
                    escape_html(&asset_kind_label(&asset.kind, locale)),
                ));
                if let Some(policy) = &asset.policy {
                    body.push_str(&format!(
                        "<p>{}</p><p><b>{}</b> {}</p></div>",
                        escape_html(&policy.required_documents),
                        labels.process,
                        escape_html(&policy.process_description)
                    ));
                } else {
                    body.push_str(&format!(
                        "<p class=\"muted\">{}</p></div>",
                        labels.no_policy
                    ));
                }
            }
        }
        "legal" => {
            let mut ids = BTreeSet::new();
            let mut unmatched = Vec::new();
            for asset in &data.assets {
                if let Some(policy) = &asset.policy {
                    for id in policy.legal_template_ids.split(',') {
                        if !id.trim().is_empty() {
                            ids.insert(id.trim().to_string());
                        }
                    }
                }
                if asset
                    .policy
                    .as_ref()
                    .map(|policy| {
                        policy
                            .legal_template_ids
                            .split(',')
                            .all(|id| id.trim().is_empty())
                    })
                    .unwrap_or(true)
                {
                    unmatched.push(asset.name.as_str());
                }
            }
            let templates: Vec<LegalTemplate> = serde_json::from_str(LEGAL_JSON)
                .map_err(|e| PlatformError::new("INTERNAL", format!("法律模板解析失败: {e}")))?;
            body.push_str(&format!("<h2>{}</h2>", labels.documents));
            for id in &ids {
                let template = templates.iter().find(|item| &item.id == id);
                match template {
                    Some(template) => {
                        body.push_str(&format!(
                            "<div class=\"card\"><h3>{}</h3><p class=\"muted\">{}</p><ol>",
                            escape_html(&template.title),
                            escape_html(&template.summary)
                        ));
                        for section in &template.sections {
                            body.push_str(&format!("<li>{}</li>", escape_html(section)));
                        }
                        body.push_str("</ol></div>");
                    }
                    None => body.push_str(&format!("<p class=\"mono\">{}</p>", escape_html(id))),
                }
            }
            if !unmatched.is_empty() {
                body.push_str(&format!("<h2>{}</h2><ul>", labels.unmatched));
                for name in unmatched {
                    body.push_str(&format!("<li>{}</li>", escape_html(name)));
                }
                body.push_str("</ul>");
            }
            body.push_str(
                "<p class=\"muted\">模板仅供参考，签署前需由执业律师按当地法律审阅。</p>",
            );
        }
        "toolkit" => {
            for asset in &data.assets {
                let Some(policy) = &asset.policy else {
                    body.push_str(&format!(
                        "<div class=\"card\"><h3>{}</h3><p class=\"muted\">{} · {}</p><p>{}</p><p>{}</p></div>",
                        escape_html(&asset.name),
                        escape_html(&asset_kind_label(&asset.kind, locale)),
                        escape_html(&asset.platform),
                        labels.no_policy,
                        labels.unmatched_note,
                    ));
                    continue;
                };
                body.push_str(&policy_block(policy, &labels));
                if let Some(url) = safe_url(&policy.inheritance_form_url) {
                    body.push_str(&format!(
                        "<p><b>form</b> <a href=\"{}\">{}</a></p>",
                        escape_html(url),
                        escape_html(url)
                    ));
                }
                if let Some(url) = safe_url(&policy.official_policy_url) {
                    body.push_str(&format!(
                        "<p><b>policy</b> <a href=\"{}\">{}</a></p>",
                        escape_html(url),
                        escape_html(url)
                    ));
                }
            }
        }
        _ => {
            return Err(PlatformError::invalid_args(format!(
                "未知交付物类型: {kind}"
            )));
        }
    }

    body.push_str(&format!(
        "<h2>{}</h2><p class=\"mono\">{}</p><p class=\"muted\">{}</p>",
        labels.generated,
        escape_html(&date),
        labels.provenance
    ));
    Ok((title, body))
}

const HANDOFF_CSS: &str = r##"*{box-sizing:border-box}body{margin:0;background:#f2f4f1;color:#182330;font-family:system-ui,-apple-system,'Noto Sans SC','PingFang SC',sans-serif;line-height:1.78;-webkit-font-smoothing:antialiased}.page{max-width:920px;margin:0 auto;padding:30px 18px 72px}.eyebrow{margin:0 0 8px;font-size:12px;letter-spacing:.16em;text-transform:uppercase;color:#5a6775}.card{border:1px solid #e3e7e2;border-radius:14px;background:#ffffff;box-shadow:0 1px 2px rgba(32,37,31,.04),0 10px 28px rgba(32,37,31,.05)}.hero{padding:26px 26px 24px;background:radial-gradient(circle at 0% 0%,#eaf0f5 0,transparent 55%),#ffffff}.hero h1{font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',sans-serif;font-size:34px;font-weight:800;line-height:1.25;margin:0;letter-spacing:-.03em}.lede{margin:10px 0 0;color:#344054;font-size:15px;max-width:660px}.stats{display:grid;grid-template-columns:repeat(3,minmax(0,1fr)) minmax(170px,1.45fr);gap:10px;margin:22px 0 0}.stat{display:flex;flex-direction:column;gap:2px;padding:14px 14px 12px;border:1px solid #e3e7e2;border-radius:12px;background:#f1f4f0}.stat span{color:#5a6775;font-size:12px}.stat strong{font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',sans-serif;font-size:30px;font-weight:800;line-height:1.15;letter-spacing:-.035em;color:#182330}.stat small{font-size:12px;color:#5a6775;font-weight:400;margin-left:3px}.stat.time strong{font-size:17px;line-height:1.4;font-family:inherit;font-weight:600;margin-top:5px}.toc{display:flex;flex-wrap:wrap;gap:8px;margin:16px 0 0;padding:0;list-style:none}.toc a{display:inline-block;padding:6px 11px;border:1px solid #cfd6cf;border-radius:8px;background:#ffffff;color:#344054;font-size:12.5px;text-decoration:none}.toc a:hover{border-color:#24415f;color:#1c344e}.notice{margin:18px 0 0;padding:18px 20px;border:1px solid #e3d3b8;border-left:4px solid #84561d;border-radius:12px;background:#faf2e5}.notice h2{margin:0 0 10px;border:0;padding:0;font-size:17px;font-family:inherit;letter-spacing:0}.notice ul{display:grid;grid-template-columns:1fr 1fr;gap:8px 22px;margin:0;padding-left:18px}.notice li{margin:0;font-size:13.5px;line-height:1.72}.block{margin-top:34px;scroll-margin-top:16px}.block-head{display:flex;align-items:center;gap:12px;margin-bottom:12px}.block-head .num{display:grid;flex-shrink:0;width:34px;height:34px;border-radius:50%;background:#24415f;color:#ffffff;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:12px;font-weight:600;place-items:center}.block-head h2{margin:0;padding:0;border:0;font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',sans-serif;font-size:23px;line-height:1.3}h2{font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',sans-serif;font-size:21px;margin:32px 0 10px;padding-bottom:6px;border-bottom:1px solid #dde2dd}h3{font-size:17px;margin:20px 0 6px}.muted{color:#5a6775;font-size:13.5px}.lead{margin:0 0 16px;color:#344054;font-size:14.5px}.meta{margin:0;color:#5a6775;font-size:14px}.kind-bars{display:flex;flex-direction:column;gap:9px;padding:18px 20px}.kind-row{display:grid;grid-template-columns:minmax(86px,7em) minmax(0,1fr) 28px;align-items:center;gap:12px}.kind-name{font-size:13.5px;color:#344054}.kind-track{height:11px;border-radius:999px;background:#e4e9e3;overflow:hidden}.kind-fill{display:block;height:100%;border-radius:999px;background:#24415f}.kind-row:nth-child(4n+2) .kind-fill{background:#6f8e7d}.kind-row:nth-child(4n+3) .kind-fill{background:#b47e48}.kind-row:nth-child(4n+4) .kind-fill{background:#2f5f7a}.kind-count{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:13px;text-align:right;color:#344054}.deliverable-grid{display:grid;grid-template-columns:1fr 1fr;gap:10px;margin:14px 0 6px}.deliv-card{display:flex;align-items:baseline;gap:10px;padding:14px 16px;border:1px solid #e3e7e2;border-radius:12px;background:#ffffff;text-decoration:none;color:#182330}.deliv-card:hover{border-color:#24415f}.deliv-card span{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:12px;color:#5a6775}.deliv-card strong{font-family:'Noto Sans CJK SC','PingFang SC','Microsoft YaHei',sans-serif;font-size:16px;font-weight:500}.deliv-card em{display:block;margin-top:3px;color:#5a6775;font-size:12.5px;font-style:normal}.deliv-card div{display:flex;flex-direction:column}.deliverable .card{padding:14px 16px;margin:10px 0}.mono{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:12px;word-break:break-all}table{width:100%;border-collapse:collapse;background:#ffffff;border:1px solid #e3e7e2;border-radius:12px;overflow:hidden;font-size:14px}th,td{padding:11px 12px;text-align:left;vertical-align:top;border-bottom:1px solid #e3e7e2}th{background:#f1f4f0;font-weight:600;font-size:13px;color:#344054}tr:last-child td{border-bottom:0}.table-wrap{overflow-x:auto;-webkit-overflow-scrolling:touch;border-radius:12px}.table-wrap table{min-width:680px}th{white-space:nowrap}.deliverable{margin-top:30px;padding:22px 24px;border:1px solid #e3e7e2;border-radius:14px;background:#ffffff;scroll-margin-top:16px}.deliverable>h2{margin:0 0 6px;padding:0 0 10px;border-bottom:2px solid #e3e7e2;font-size:24px;line-height:1.3}.deliverable h2{border-bottom:0}.deliverable section{margin-top:20px}.deliverable .card{background:#f1f4f0;border-color:#e3e7e2;box-shadow:none}footer{margin-top:44px;padding-top:16px;border-top:1px solid #dde2dd;color:#5a6775;font-size:13px}@media (max-width:700px){.page{padding:18px 12px 48px}.hero{padding:20px 18px}.hero h1{font-size:26px}.stats{grid-template-columns:1fr 1fr}.stat:nth-child(3),.stat.time{grid-column:1/-1}.stat strong{font-size:26px}.stat.time strong{font-size:16px}.notice{padding:15px 16px}.notice ul{grid-template-columns:1fr}.deliverable-grid{grid-template-columns:1fr}.block-head h2{font-size:20px}.deliverable{padding:18px 16px}.deliverable>h2{font-size:21px}th,td{padding:9px 9px;font-size:13px}.kind-bars{padding:15px 16px}}.claim-summary{display:flex;flex-wrap:wrap;align-items:baseline;gap:8px;margin:0 0 12px;padding:12px 16px;border:1px solid #e3e7e2;border-radius:12px;background:#f1f4f0}.claim-summary strong{font-size:22px;color:#182330}.claim-summary span{font-size:13px;color:#344054}.claim-grid{display:flex;flex-direction:column;gap:12px}.claim-card{padding:16px 18px;border:1px solid #e3e7e2;border-radius:14px;background:#fff;scroll-margin-top:16px}.claim-head{display:flex;align-items:flex-start;justify-content:space-between;gap:12px}.claim-head h3{margin:0 0 4px;font-size:18px}.claim-meta{margin:0;color:#5a6775;font-size:13px}.claim-status{flex:0 0 auto;padding:3px 10px;border-radius:999px;font-size:12px;font-weight:600;background:#eef2f6;color:#344054;white-space:nowrap}.status-preparing{background:#faf2e5;color:#7a4c17}.status-in_progress{background:#eaf0f5;color:#24415f}.status-done{background:#e8f2ec;color:#1f5c3a}.status-blocked{background:#fbece8;color:#9a3412}.claim-line{margin:8px 0 0;font-size:13.5px}.claim-note{padding:8px 10px;border-left:3px solid #24415f;background:#f5f7f9;border-radius:6px}.pack{margin:12px 0 0;padding:10px 12px;border:1px solid #e3e7e2;border-radius:10px;background:#f8faf8}.pack summary{cursor:pointer;font-weight:600;color:#24415f;font-size:14px}.pack-policy{font-size:13.5px}.pack h4{margin:12px 0 4px;font-size:13.5px;color:#344054}.pack-list{margin:0;padding-left:20px;font-size:13.5px}.pack-steps{margin:0;padding-left:22px;font-size:13.5px}.pack-link{margin:8px 0 0;font-size:13px}.pack-link a{color:#24415f;font-weight:600}.pack-risk{margin:8px 0 0;padding:8px 10px;border-left:3px solid #84561d;background:#faf2e5;border-radius:6px;font-size:13px}.badge{display:inline-block;margin-left:6px;padding:1px 7px;border-radius:999px;font-size:11.5px;font-weight:600}.badge.verified{background:#e8f2ec;color:#1f5c3a}.badge.unverified{background:#faf2e5;color:#7a4c17}.claim-form{display:grid;grid-template-columns:minmax(130px,180px) minmax(0,1fr) auto;align-items:end;gap:10px;margin-top:12px;padding-top:12px;border-top:1px dashed #dde2dd}.claim-form label{display:flex;flex-direction:column;gap:4px;font-size:12px;color:#5a6775}.claim-form select,.claim-form textarea{width:100%;padding:8px 9px;border:1px solid #cfd6cf;border-radius:8px;background:#fff;color:#182330;font:inherit;font-size:13.5px}.claim-form textarea{resize:vertical;min-height:40px}.claim-submit{padding:9px 14px;border:1px solid #24415f;border-radius:8px;background:#24415f;color:#fff;font:inherit;font-size:13.5px;font-weight:600;cursor:pointer}.claim-submit:hover{background:#1c344e}@media (max-width:700px){.claim-form{grid-template-columns:1fr}.claim-card{padding:14px}.claim-head h3{font-size:16.5px}}@media print{body{background:#fff}.page{padding:0;max-width:none}.hero{box-shadow:none}.toc,.deliverable-grid{display:none}.notice{background:#fff}.card,.deliverable,table,.claim-card{break-inside:avoid}.deliverable{break-before:page;border:0;padding:0}.deliverable:first-of-type{break-before:auto}.claim-form{display:none}}"##;

struct HandoffContact {
    name: String,
    relation: String,
    executor: bool,
    phone: String,
    email: String,
    note: String,
}

fn handoff_contacts(store: &Store) -> Result<Vec<HandoffContact>, PlatformError> {
    store
        .read(|conn| {
            let mut stmt = conn.prepare(
                "SELECT name, coalesce(relation,''), is_executor, coalesce(phone,''),
                        coalesce(email,''), coalesce(share_note,'')
                 FROM heirs ORDER BY sort_order, id",
            )?;
            let rows = stmt.query_map([], |r| {
                let executor: i64 = r.get(2)?;
                Ok(HandoffContact {
                    name: r.get(0)?,
                    relation: r.get(1)?,
                    executor: executor != 0,
                    phone: r.get(3)?,
                    email: r.get(4)?,
                    note: r.get(5)?,
                })
            })?;
            rows.collect()
        })
        .map_err(|e| PlatformError::new("INTERNAL", format!("读取继承人联系人失败: {e}")))
}

/// Standalone mobile-friendly read-only page for the family handoff link.
/// Bodies come from the same renderer as the downloadable deliverables so the
/// two can never drift; every holder-entered field is escaped.
fn handoff_time(value: &str) -> String {
    // Family-facing pages are Chinese and read by relatives in China; the
    // database stores UTC, so show Beijing time explicitly instead of a raw
    // "+00:00" timestamp that looks eight hours earlier than the owner's clock.
    let offset = chrono::FixedOffset::east_opt(8 * 3600).expect("UTC+8 is a valid fixed offset");
    match chrono::DateTime::parse_from_rfc3339(value) {
        Ok(parsed) => parsed
            .with_timezone(&offset)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
        Err(_) => value.to_string(),
    }
}

fn asset_kind_zh(kind: &str) -> &'static str {
    match kind {
        "account" => "数字账号",
        "file" => "文件与资料",
        "device" => "设备",
        "domain" => "域名与网站",
        "subscription" => "订阅服务",
        "physical" => "实物与收藏",
        "financial" => "金融资产",
        "real_estate" => "不动产",
        "vehicle" => "车辆/船舶",
        "intellectual_property" => "知识产权",
        "business" => "企业经营",
        "virtual_item" => "虚拟物品",
        "membership" => "会员/积分",
        "identity" => "身份/权益",
        _ => "其他",
    }
}

fn asset_kind_label(kind: &str, locale: &str) -> String {
    if locale != "en-US" {
        return asset_kind_zh(kind).to_string();
    }
    match kind {
        "account" => "Accounts",
        "file" => "Files & documents",
        "device" => "Devices",
        "domain" => "Domains & websites",
        "subscription" => "Subscriptions",
        "physical" => "Physical items",
        "financial" => "Financial assets",
        "real_estate" => "Real estate",
        "vehicle" => "Vehicles",
        "intellectual_property" => "Intellectual property",
        "business" => "Business interests",
        "virtual_item" => "Virtual items",
        "membership" => "Memberships & points",
        "identity" => "Identity & benefits",
        _ => "Other",
    }
    .to_string()
}

fn handoff_asset_bars(assets: &[AssetLine]) -> String {
    let mut counts: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    for asset in assets {
        *counts.entry(asset_kind_zh(&asset.kind)).or_insert(0) += 1;
    }
    if counts.is_empty() {
        return "<p class=\"muted\">持有人尚未登记有效资产。</p>".to_string();
    }
    let mut rows: Vec<(&str, usize)> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let max = rows.iter().map(|row| row.1).max().unwrap_or(1).max(1);
    let mut html = String::from("<div class=\"card kind-bars\">");
    for (label, count) in rows {
        let width = ((count as f64 / max as f64) * 100.0).round().max(6.0) as i64;
        html.push_str(&format!(
            "<div class=\"kind-row\"><span class=\"kind-name\">{label}</span><span class=\"kind-track\" aria-hidden=\"true\"><span class=\"kind-fill\" style=\"width:{width}%\"></span></span><strong class=\"kind-count\">{count}</strong></div>"
        ));
    }
    html.push_str("</div>");
    html
}

pub fn handoff_page(store: &Store, released_at: &str) -> Result<String, PlatformError> {
    handoff_page_inner(store, released_at, false, None)
}

/// Live family page with the per-link claim action secret, so zero-script
/// progress forms keep working after the passcode gate.
pub fn handoff_page_with_link(
    store: &Store,
    released_at: &str,
    link_id: i64,
) -> Result<String, PlatformError> {
    handoff_page_inner(store, released_at, false, Some(link_id))
}

/// Self-contained copy the holder can keep, print or hand over offline.
/// Unlike the bearer link it never expires, so its boundary copy says so, and
/// it carries a checksum the family can re-compute to prove the file was not
/// altered after export.
pub fn handoff_offline_page(store: &Store, generated_at: &str) -> Result<String, PlatformError> {
    let html = handoff_page_inner(store, generated_at, true, None)?;
    Ok(stamp_offline_checksum(html))
}

/// 64 zero characters stand in for the checksum while it is being computed.
pub const OFFLINE_CHECKSUM_PLACEHOLDER: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

/// Insert the self-checksum block before `</footer>` and replace its placeholder
/// with the SHA-256 of the whole document computed with the placeholder in place.
/// To verify, replace the displayed 64 hex digits back with 64 zeros and hash the
/// file again: a match proves nothing else in the page was edited.
fn stamp_offline_checksum(html: String) -> String {
    const ANCHOR: &str = "</footer></main></body></html>";
    let block = format!(
        "<p class=\"checksum\">内容自校验（SHA-256）：<code class=\"mono\" id=\"dgl-checksum\">{OFFLINE_CHECKSUM_PLACEHOLDER}</code><br>自检方法：把上面这串 64 位十六进制改成 64 个 0，再用 <code>sha256sum</code> 对整份 HTML 文件求值，结果应等于上面这串校验和；对不上说明文件在导出后被改动过。</p>"
    );
    let Some(pos) = html.rfind(ANCHOR) else {
        return html;
    };
    let mut stamped = String::with_capacity(html.len() + block.len());
    stamped.push_str(&html[..pos]);
    stamped.push_str(&block);
    stamped.push_str(&html[pos..]);
    let digest = hash(stamped.as_bytes());
    stamped.replacen(OFFLINE_CHECKSUM_PLACEHOLDER, &digest, 1)
}

fn claim_status_zh(status: &str) -> &'static str {
    match status {
        "preparing" => "材料准备中",
        "in_progress" => "办理中",
        "done" => "已办结",
        "blocked" => "受阻",
        _ => "待准备",
    }
}

/// Execute-ready claim packs for the family page. Each asset gets its own
/// policy-derived document checklist, ordered steps, official links and (when
/// rendered for a live link) a zero-script form to update status/notes.
fn claim_page_section(
    store: &Store,
    link_id: Option<i64>,
) -> Result<(String, usize, usize), PlatformError> {
    let case = claim::case_view(store)
        .map_err(|error| PlatformError::new("INTERNAL", format!("读取认领案件失败: {error}")))?;
    let tasks = case["tasks"].as_array().cloned().unwrap_or_default();
    let total = tasks.len();
    let done = case["done"].as_u64().unwrap_or(0) as usize;
    if total == 0 {
        return Ok((
            "<p class=\"muted\">持有人尚未登记有效资产，暂无可生成的认领包。</p>".to_string(),
            0,
            0,
        ));
    }
    let secret = match link_id {
        Some(id) => Some(claim::ensure_family_secret(store, id).map_err(|error| {
            PlatformError::new("INTERNAL", format!("生成认领页面凭证失败: {error}"))
        })?),
        None => None,
    };
    let mut html = String::from(
        "<p class=\"lead\">每项资产一份认领包：先看材料清单，再按步骤办理，最后把进度和备注留在本页。进度只保存在持有人自己的数据库里。</p>",
    );
    html.push_str(&format!(
        "<div class=\"claim-summary\"><strong>{done}/{total}</strong><span>已办结</span><span class=\"muted\">状态统计：待准备 {todo} · 准备中 {preparing} · 办理中 {progress} · 受阻 {blocked}</span></div>",
        todo = case["counts"]["todo"].as_i64().unwrap_or(0),
        preparing = case["counts"]["preparing"].as_i64().unwrap_or(0),
        progress = case["counts"]["inProgress"].as_i64().unwrap_or(0),
        blocked = case["counts"]["blocked"].as_i64().unwrap_or(0),
    ));
    html.push_str("<div class=\"claim-grid\">");
    for task in &tasks {
        let asset_id = task["assetId"].as_str().unwrap_or("");
        let name = escape_html(task["assetName"].as_str().unwrap_or("未命名资产"));
        let platform = escape_html(task["platform"].as_str().unwrap_or(""));
        let kind = asset_kind_label(task["kind"].as_str().unwrap_or("other"), "zh-CN");
        let status = task["status"].as_str().unwrap_or("todo");
        let note = task["note"].as_str().unwrap_or("");
        let assignee = task["assignee"].as_str().unwrap_or("");
        let beneficiary = task["beneficiary"].as_str().unwrap_or("");
        let credential = task["credentialLocation"].as_str().unwrap_or("");
        let pack = &task["pack"];
        let policy_name = pack["policyName"].as_str().unwrap_or("");
        let verified = pack["policyStatus"].as_str() == Some("verified");
        let docs = pack["requiredDocuments"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let steps = pack["processSteps"].as_array().cloned().unwrap_or_default();
        let mut card = String::new();
        card.push_str(&format!(
            "<article class=\"claim-card\" id=\"claim-{asset_id}\"><header class=\"claim-head\"><div><h3>{name}</h3><p class=\"claim-meta\">{platform} · {kind}{beneficiary}</p></div><span class=\"claim-status status-{status}\">{label}</span></header>",
            beneficiary = if beneficiary.trim().is_empty() {
                String::new()
            } else {
                format!(" · 受益人：{}", escape_html(beneficiary))
            },
            label = claim_status_zh(status),
        ));
        if !credential.trim().is_empty() {
            card.push_str(&format!(
                "<p class=\"claim-line\"><b>凭证位置：</b>{}</p>",
                escape_html(credential)
            ));
        }
        card.push_str("<details class=\"pack\"><summary>查看认领包：所需材料与办理步骤</summary>");
        if pack["hasPolicy"].as_bool() == Some(true) {
            card.push_str(&format!(
                "<p class=\"pack-policy\"><b>匹配政策：</b>{} <span class=\"badge {tone}\">{tone_label}</span>{time}{difficulty}</p>",
                escape_html(policy_name),
                tone = if verified { "verified" } else { "unverified" },
                tone_label = if verified { "已人工核实" } else { "尚未人工核实" },
                time = if pack["estimatedTime"].as_str().unwrap_or("").is_empty() {
                    String::new()
                } else {
                    format!(" · 预计 {}", escape_html(pack["estimatedTime"].as_str().unwrap_or("")))
                },
                difficulty = if pack["difficulty"].as_str().unwrap_or("").is_empty() {
                    String::new()
                } else {
                    format!(" · 难度 {}", escape_html(pack["difficulty"].as_str().unwrap_or("")))
                },
            ));
        } else {
            card.push_str("<p class=\"pack-policy muted\"><b>暂未匹配到政策条目：</b>按通用官方渠道核实并记录工单。</p>");
        }
        card.push_str("<h4>所需材料</h4><ul class=\"pack-list\">");
        for doc in &docs {
            card.push_str(&format!(
                "<li>{}</li>",
                escape_html(doc.as_str().unwrap_or(""))
            ));
        }
        card.push_str("</ul><h4>办理步骤</h4><ol class=\"pack-steps\">");
        for step in &steps {
            card.push_str(&format!(
                "<li>{}</li>",
                escape_html(step.as_str().unwrap_or(""))
            ));
        }
        card.push_str("</ol>");
        if let Some(url) = pack["policySourceUrl"].as_str().and_then(safe_url) {
            card.push_str(&format!(
                "<p class=\"pack-link\"><a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">打开官方政策/帮助入口</a></p>",
                escape_html(url)
            ));
        }
        if let Some(url) = pack["inheritanceFormUrl"].as_str().and_then(safe_url) {
            card.push_str(&format!(
                "<p class=\"pack-link\"><a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">官方表格/入口</a></p>",
                escape_html(url)
            ));
        }
        if !pack["riskWarnings"]
            .as_str()
            .unwrap_or("")
            .trim()
            .is_empty()
        {
            card.push_str(&format!(
                "<p class=\"pack-risk\"><b>风险提示：</b>{}</p>",
                escape_html(pack["riskWarnings"].as_str().unwrap_or("").trim())
            ));
        }
        if !pack["policyProvenanceNote"]
            .as_str()
            .unwrap_or("")
            .trim()
            .is_empty()
        {
            card.push_str(&format!(
                "<p class=\"muted\">{}</p>",
                escape_html(pack["policyProvenanceNote"].as_str().unwrap_or("").trim())
            ));
        }
        card.push_str("</details>");
        if !note.trim().is_empty() {
            card.push_str(&format!(
                "<p class=\"claim-line claim-note\"><b>办理备注：</b>{}</p>",
                escape_html(note.trim())
            ));
        }
        if !assignee.trim().is_empty() {
            card.push_str(&format!(
                "<p class=\"claim-line\"><b>负责人：</b>{}</p>",
                escape_html(assignee.trim())
            ));
        }
        if let Some(secret) = &secret {
            let mut options = String::new();
            for (value, label) in [
                ("todo", "待准备"),
                ("preparing", "材料准备中"),
                ("in_progress", "办理中"),
                ("done", "已办结"),
                ("blocked", "受阻"),
            ] {
                options.push_str(&format!(
                    "<option value=\"{value}\"{}>{label}</option>",
                    if value == status { " selected" } else { "" }
                ));
            }
            let note_esc = escape_html(note);
            let secret_esc = escape_html(secret);
            let asset_esc = escape_html(asset_id);
            card.push_str(&format!(
                "<form method=\"post\" action=\"\" class=\"claim-form\"><input type=\"hidden\" name=\"claimSecret\" value=\"{secret_esc}\"><input type=\"hidden\" name=\"assetId\" value=\"{asset_esc}\"><label>办理进度<select name=\"status\">{options}</select></label><label>办理备注<textarea name=\"note\" rows=\"2\" maxlength=\"500\" placeholder=\"例如：已联系客服，工单号/缺什么材料\">{note_esc}</textarea></label><button type=\"submit\" class=\"claim-submit\">更新进度</button></form>"
            ));
        }
        card.push_str("</article>");
        html.push_str(&card);
    }
    html.push_str("</div>");
    Ok((html, done, total))
}

fn handoff_page_inner(
    store: &Store,
    released_at: &str,
    offline: bool,
    link_id: Option<i64>,
) -> Result<String, PlatformError> {
    let data = collect(store)?;
    let contacts = handoff_contacts(store)?;
    let holder_raw = if data.holder.trim().is_empty() {
        "（未填写持有人）"
    } else {
        data.holder.trim()
    };
    let holder = escape_html(holder_raw);
    let asset_count = data.assets.len();
    let heir_count = contacts.len();

    let mut contacts_html = String::new();
    if contacts.is_empty() {
        contacts_html.push_str("<p class=\"muted\">持有人尚未登记继承人联系人。</p>");
    } else {
        contacts_html.push_str(
            "<div class=\"table-wrap\"><table><thead><tr><th>姓名</th><th>关系</th><th>角色</th><th>电话</th><th>邮箱</th><th>给家人的说明</th></tr></thead><tbody>",
        );
        for c in &contacts {
            let or_dash = |value: &str| {
                if value.trim().is_empty() {
                    "—".to_string()
                } else {
                    escape_html(value.trim())
                }
            };
            contacts_html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                escape_html(c.name.trim()),
                or_dash(&c.relation),
                if c.executor {
                    "主执行人"
                } else {
                    "继承人"
                },
                or_dash(&c.phone),
                or_dash(&c.email),
                or_dash(&c.note),
            ));
        }
        contacts_html.push_str("</tbody></table></div>");
    }

    let mut sections_html = String::new();
    for (kind, label, summary) in [
        ("report", "数字遗产报告", "持有人、继承人、资产清单与待办"),
        ("checklist", "办理清单", "按平台拆开的步骤与所需材料"),
        ("legal", "法律模板参考", "可打印、按需修改的声明与授权草稿"),
        (
            "toolkit",
            "沟通与材料工具包",
            "沟通话术、联系顺序与材料整理页",
        ),
    ] {
        let (_, body) = build_body(kind, "zh-CN", &data)?;
        let inner = match body.split_once("</h1>") {
            Some((_, rest)) => match rest.strip_prefix("<p class=\"muted\">") {
                Some(after) => match after.find("</p>") {
                    Some(end) => after[end + 4..].to_string(),
                    None => rest.to_string(),
                },
                None => rest.to_string(),
            },
            None => body,
        };
        sections_html.push_str(&format!(
            "<section class=\"deliverable\" id=\"{kind}\"><h2>{label}</h2><p class=\"muted\">{summary}</p>{inner}</section>"
        ));
    }

    let (claim_html, claim_done, claim_total) = claim_page_section(store, link_id)?;
    let claim_heading = if claim_total == 0 {
        "认领案件中心".to_string()
    } else {
        format!("认领案件中心（{claim_done}/{claim_total} 已办结）")
    };
    let kind_bars = handoff_asset_bars(&data.assets);
    let generated = escape_html(&handoff_time(&Utc::now().to_rfc3339()));
    let released = escape_html(&handoff_time(released_at));
    let page_title = if offline {
        "离线家庭交接包"
    } else {
        "家人领取页"
    };
    let time_label = if offline {
        "交接包生成时间（北京时间）"
    } else {
        "触发交付时间（北京时间）"
    };
    let boundary = if offline {
        "<li>这是<b>离线副本</b>：不依赖服务器，断网或换机也能打开；持有人之后修改或撤销不会自动更新到这份文件，请妥善保管并只交给信任的家人。</li>"
    } else {
        "<li>此链接只读，持有人签到或手动撤销后会立即失效；请仅转发给信任的家人。</li>"
    };
    let footer = if offline {
        format!("本页由 DigiLegacy 导出为离线家庭交接包 · 页面生成时间：{generated}（北京时间） · 离线副本不会随系统修改或撤销自动更新，请妥善保管")
    } else {
        format!("本页由 DigiLegacy 在触发交付后生成 · 页面生成时间：{generated}（北京时间） · 链接持有人撤销或签到时即失效")
    };
    let html = format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"robots\" content=\"noindex,nofollow\"><meta name=\"referrer\" content=\"no-referrer\"><title>{page_title} · {holder}</title><style>{HANDOFF_CSS}</style></head><body><main class=\"page\">\
<header class=\"card hero\"><p class=\"eyebrow\">DigiLegacy · {page_title}</p><h1>{holder} 的数字遗产交付</h1><p class=\"lede\">这是一份留给家人的只读交付包：先看提醒，再按联系人、资产概况和四份交付物一步步办理。</p><div class=\"stats\"><div class=\"stat\"><span>登记有效资产</span><strong>{asset_count}<small>项</small></strong></div><div class=\"stat\"><span>继承人联系人</span><strong>{heir_count}<small>位</small></strong></div><div class=\"stat\"><span>交付物</span><strong>4<small>份</small></strong></div><div class=\"stat time\"><span>{time_label}</span><strong>{released}</strong></div></div></header>\
<nav aria-label=\"本页内容\"><ul class=\"toc\"><li><a href=\"#before\">开始之前</a></li><li><a href=\"#asset-mix\">资产构成</a></li><li><a href=\"#heirs\">继承人联系人</a></li><li><a href=\"#deliverables\">交付物</a></li><li><a href=\"#claim\">认领案件</a></li><li><a href=\"#report\">家庭报告</a></li><li><a href=\"#checklist\">执行清单</a></li><li><a href=\"#legal\">法律模板</a></li><li><a href=\"#toolkit\">工具包</a></li></ul></nav>\
<div class=\"notice\" id=\"before\"><h2>开始之前请先读</h2><ul><li>本页只记录资产在哪里、怎么办理、需要什么材料与政策提示，<b>不包含任何密码、私钥或恢复码</b>。需要登录或身份验证时，请走各平台官方的本人验证、继承或客服流程。</li><li>政策条目按系统记录状态展示，多数尚未经官方核实，也不构成法律意见；涉及金额较大、权属争议或诉讼时，请咨询执业律师。</li><li>本页内容来自持有人生前的登记，可能不完整或已过时，请与平台最新规则相互核对。</li>{boundary}</ul></div>\
<section class=\"block\" id=\"asset-mix\"><div class=\"block-head\"><span class=\"num\">01</span><h2>资产构成（{asset_count} 项）</h2></div><p class=\"lead\">按类型看，持有人登记了这些资产；详细清单与办理方式在报告和清单里。</p>{kind_bars}</section>\
<section class=\"block\" id=\"heirs\"><div class=\"block-head\"><span class=\"num\">02</span><h2>继承人联系人（{heir_count} 位）</h2></div>{contacts_html}</section>\
<section class=\"block\" id=\"deliverables\"><div class=\"block-head\"><span class=\"num\">03</span><h2>交付物</h2></div><p class=\"lead\">下面四份文件来自同一份记录，可以打印，也可以另存；每一份都能单独打开。</p><div class=\"deliverable-grid\"><a class=\"deliv-card\" href=\"#report\"><span>01</span><div><strong>数字遗产报告</strong><em>持有人、继承人、资产清单与待办</em></div></a><a class=\"deliv-card\" href=\"#checklist\"><span>02</span><div><strong>办理清单</strong><em>按平台拆开的步骤与所需材料</em></div></a><a class=\"deliv-card\" href=\"#legal\"><span>03</span><div><strong>法律模板参考</strong><em>可打印、按需修改的声明与授权草稿</em></div></a><a class=\"deliv-card\" href=\"#toolkit\"><span>04</span><div><strong>沟通与材料工具包</strong><em>沟通话术、联系顺序与材料整理页</em></div></a></div>{sections_html}</section>\n<section class=\"block\" id=\"claim\"><div class=\"block-head\"><span class=\"num\">04</span><h2>{claim_heading}</h2></div>{claim_html}</section>\
<footer>{footer}</footer></main></body></html>"
    );
    Ok(html)
}

fn safe_url(url: &str) -> Option<&str> {
    let value = url.trim();
    if value.starts_with("https://") || value.starts_with("http://") {
        Some(value)
    } else {
        None
    }
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn enqueue(store: &Store, kind: &str, locale: &str) -> Result<String, PlatformError> {
    validate(kind, locale)?;
    let job_id = format!(
        "job_{}_{}_deliver_export",
        Utc::now().timestamp_millis(),
        JOB_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let created = Utc::now().to_rfc3339();
    store
        .write(|conn| {
            conn.execute(
                "INSERT INTO jobs (id,kind,status,progress,payload_json,result_json,created_at,updated_at)
                 VALUES (?1,'deliver.export','queued',0,?2,'{}',?3,?3)",
                rusqlite::params![job_id, json!({ "kind": kind, "locale": locale }).to_string(), created],
            )?;
            Ok(())
        })
        .map_err(|e| PlatformError::new("INTERNAL", format!("交付任务入队失败: {e}")))?;
    Ok(job_id)
}

pub fn run_job(store: &Store, job_id: &str) -> Result<Value, PlatformError> {
    let payload = store
        .read(|conn| {
            conn.query_row(
                "SELECT payload_json FROM jobs WHERE id=?1 AND kind='deliver.export'",
                [job_id],
                |row| row.get::<_, String>(0),
            )
        })
        .map_err(|e| PlatformError::new("INTERNAL", format!("读取交付任务失败: {e}")))?;
    let payload: Value = serde_json::from_str(&payload).unwrap_or_else(|_| json!({}));
    let kind = payload.get("kind").and_then(Value::as_str).unwrap_or("");
    let locale = payload
        .get("locale")
        .and_then(Value::as_str)
        .unwrap_or("zh-CN");
    validate(kind, locale)?;

    let now = Utc::now();
    // The offline handoff pack is the same self-contained, zero-script HTML
    // the family page uses: one file that prints and reads without a server.
    let html = if kind == "handoff" {
        handoff_offline_page(store, &now.to_rfc3339())?
    } else {
        let data = collect(store)?;
        let (title, body) = build_body(kind, locale, &data)?;
        render_page(&title, &body, locale)
    };
    let bytes = html.as_bytes();
    let dir = export_dir(store);
    std::fs::create_dir_all(&dir)
        .map_err(|e| PlatformError::new("IO", format!("创建导出目录失败: {e}")))?;
    let file_name = if kind == "handoff" {
        format!("digilegacy-handoff-{}.html", now.format("%Y%m%d-%H%M%S"))
    } else {
        format!("{job_id}.html")
    };
    let path = dir.join(&file_name);
    let hash = hash(bytes);
    let generated_at = now.to_rfc3339();

    std::fs::write(&path, bytes)
        .map_err(|e| PlatformError::new("IO", format!("写入交付物失败: {e}")))?;
    store
        .write(|conn| {
            conn.execute(
                "INSERT INTO deliverable_exports (kind,locale,generated_at,template_version,file_hash,path)
                 VALUES (?1,?2,?3,'m2-html-v1',?4,?5)",
                rusqlite::params![kind, locale, generated_at, hash, path.to_string_lossy()],
            )?;
            Ok(())
        })
        .map_err(|e| PlatformError::new("INTERNAL", e.to_string()))?;

    Ok(json!({
        "jobId": job_id,
        "path": path.to_string_lossy(),
        "status": "succeeded",
        "progress": 1.0,
        "fileName": file_name,
        "downloadUrl": format!("/api/v1/exports/{job_id}"),
        "generatedAt": generated_at,
        "hash": hash,
    }))
}

pub fn export(store: &Store, kind: &str, locale: &str) -> Result<Value, PlatformError> {
    let job_id = enqueue(store, kind, locale)?;
    match run_job(store, &job_id) {
        Ok(result) => {
            crate::jobs::finish(store, &job_id, result.clone())?;
            Ok(result)
        }
        Err(error) => {
            let _ = crate::jobs::fail(store, &job_id, &error.code, &error.message);
            Err(error)
        }
    }
}

fn validate(kind: &str, locale: &str) -> Result<(), PlatformError> {
    if !matches!(
        kind,
        "report" | "checklist" | "legal" | "toolkit" | "handoff"
    ) {
        return Err(PlatformError::invalid_args(format!(
            "未知交付物类型: {kind}"
        )));
    }
    if !matches!(locale, "zh-CN" | "en-US") {
        return Err(PlatformError::invalid_args(format!("未知语言: {locale}")));
    }
    Ok(())
}

pub fn read_export(store: &Store, job_id: &str) -> Result<(String, Vec<u8>), PlatformError> {
    let result = store
        .read(|conn| {
            conn.query_row(
                "SELECT status, result_json FROM jobs WHERE id=?1",
                [job_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
        })
        .map_err(|e| PlatformError::new("INTERNAL", e.to_string()))?
        .ok_or_else(|| PlatformError::not_found("交付物任务"))?;
    if result.0 != "succeeded" {
        return Err(PlatformError::new("CONFLICT", "交付物尚未完成"));
    }
    let payload: Value = serde_json::from_str(&result.1)
        .map_err(|e| PlatformError::new("INTERNAL", e.to_string()))?;
    let path = payload["path"]
        .as_str()
        .ok_or_else(|| PlatformError::new("INTERNAL", "任务缺少文件路径"))?;
    let file_name = payload["fileName"]
        .as_str()
        .unwrap_or("deliverable.html")
        .to_string();
    let root = export_dir(store)
        .canonicalize()
        .map_err(|e| PlatformError::new("IO", format!("导出目录不可读: {e}")))?;
    let canonical = Path::new(path)
        .canonicalize()
        .map_err(|e| PlatformError::new("IO", format!("交付物文件不可读: {e}")))?;
    if !canonical.starts_with(&root) {
        return Err(PlatformError::new("FORBIDDEN", "交付物路径越界"));
    }
    let bytes = std::fs::read(canonical)
        .map_err(|e| PlatformError::new("IO", format!("读取交付物失败: {e}")))?;
    Ok((file_name, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use digilegacy_domains::policy;
    use std::sync::Arc;

    fn temp_store(tag: &str) -> Store {
        let path = std::env::temp_dir().join(format!(
            "dgl_deliver_{tag}_{}_{}.db",
            std::process::id(),
            Utc::now().timestamp_micros()
        ));
        Store::open(path, None).unwrap()
    }

    #[test]
    fn async_export_runs_through_job_queue() {
        let store = temp_store("async");
        policy::seed_if_empty(&store).unwrap();
        let app = crate::Application::new(Arc::new(store));
        let job_id = enqueue(app.store(), "report", "zh-CN").unwrap();
        assert_eq!(
            crate::jobs::get(app.store(), &job_id).unwrap().status,
            "queued"
        );
        assert!(crate::jobs::run_one(&app).unwrap());
        let detail = crate::jobs::get(app.store(), &job_id).unwrap();
        assert_eq!(detail.status, "succeeded");
        assert!(detail.result["fileName"]
            .as_str()
            .unwrap()
            .ends_with(".html"));
        let (_, bytes) = read_export(app.store(), &job_id).unwrap();
        assert!(bytes.starts_with(b"<!doctype html>"));
    }

    #[test]
    fn unmatched_assets_render_legal_and_toolkit_fallbacks() {
        let store = temp_store("unmatched");
        policy::seed_if_empty(&store).unwrap();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT OR IGNORE INTO platforms (id,name,category) VALUES (0,'未分类','unknown')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO digital_assets (platform_id,category,account_description,created_at,updated_at) VALUES (0,'other','未匹配资产','now','now')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let legal = export(&store, "legal", "zh-CN").unwrap();
        let (_, bytes) = read_export(&store, legal["jobId"].as_str().unwrap()).unwrap();
        let html = String::from_utf8(bytes).unwrap();
        assert!(html.contains("以下资产未匹配政策"));
        assert!(html.contains("未匹配资产"));
        let toolkit = export(&store, "toolkit", "zh-CN").unwrap();
        let (_, bytes) = read_export(&store, toolkit["jobId"].as_str().unwrap()).unwrap();
        let html = String::from_utf8(bytes).unwrap();
        assert!(html.contains("未匹配资产"));
        assert!(html.contains("暂未生成办理流程"));
        let _ = std::fs::remove_file(store.path());
    }

    #[test]
    fn exports_and_downloads_real_html() {
        let store = temp_store("report");
        policy::seed_if_empty(&store).unwrap();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT OR IGNORE INTO platforms (id,name,category) VALUES (0,'未分类','unknown')",
                    [],
                )?;
                conn.execute(
                    "INSERT OR IGNORE INTO platforms (id,name,category) VALUES (1,'支付宝','支付')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO digital_assets (platform_id,category,created_at,updated_at) VALUES (1,'account','now','now')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let job = export(&store, "report", "zh-CN").unwrap();
        let id = job["jobId"].as_str().unwrap().to_string();
        assert_eq!(job["status"], "succeeded");
        let (file_name, bytes) = read_export(&store, &id).unwrap();
        assert!(file_name.ends_with(".html"));
        assert!(bytes.starts_with(b"<!doctype html>"));
        let html = String::from_utf8(bytes).unwrap();
        assert_eq!(
            html.matches("<div class=\"card\">").count(),
            html.matches("</div>").count()
        );
        assert!(html.contains("支付宝"));
        assert!(html.contains("所需材料"));

        let legal = export(&store, "legal", "zh-CN").unwrap();
        let (_, legal_bytes) = read_export(&store, legal["jobId"].as_str().unwrap()).unwrap();
        let legal_html = String::from_utf8(legal_bytes).unwrap();
        assert!(legal_html.contains("数字遗产继承声明"));
        assert!(legal_html.contains("执业律师"));
        let _ = std::fs::remove_file(store.path());
    }
    #[test]
    fn handoff_export_is_a_self_contained_script_free_pack() {
        let store = temp_store("handoff_export");
        policy::seed_if_empty(&store).unwrap();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO user_profile (id, full_name, created_at, updated_at) VALUES (1, '林建国', 'now', 'now')
                     ON CONFLICT(id) DO UPDATE SET full_name=excluded.full_name",
                    [],
                )?;
                conn.execute(
                    "INSERT OR IGNORE INTO platforms (id,name,category) VALUES (1,'腾讯QQ邮箱','邮箱')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO digital_assets (platform_id,category,account_description,created_at,updated_at) VALUES (1,'account','家庭邮箱（主邮箱）','now','now')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let exported = export(&store, "handoff", "zh-CN").unwrap();
        let job_id = exported["jobId"].as_str().unwrap();
        let file_name = exported["fileName"].as_str().unwrap();
        assert!(file_name.starts_with("digilegacy-handoff-"));
        let (name, bytes) = read_export(&store, job_id).unwrap();
        assert_eq!(name, file_name);
        let html = String::from_utf8(bytes).unwrap();
        assert!(html.contains("林建国"));
        assert!(html.contains("家庭邮箱"));
        assert!(html.contains("数字遗产报告"));
        assert!(html.contains("办理清单"));
        assert!(html.contains("法律模板"));
        assert!(html.contains("工具包"));
        assert!(html.contains("@media print"));
        assert!(!html.contains("<script"));
        let _ = std::fs::remove_file(store.path());
    }

    #[test]
    fn offline_pack_is_self_contained_and_carries_a_recomputable_checksum() {
        let store = temp_store("handoff_offline_selfcheck");
        policy::seed_if_empty(&store).unwrap();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO user_profile (id, full_name, created_at, updated_at) VALUES (1, '林建国', 'now', 'now')
                     ON CONFLICT(id) DO UPDATE SET full_name=excluded.full_name",
                    [],
                )?;
                conn.execute(
                    "INSERT OR IGNORE INTO platforms (id,name,category) VALUES (1,'支付宝','支付')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO digital_assets (platform_id,category,account_description,created_at,updated_at) VALUES (1,'account','主账号','now','now')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO heirs (name,relation,phone,email,share_note,is_executor,created_at,updated_at)
                     VALUES ('林若岚','妹妹','13800000000','sister@example.com','',1,'now','now')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let html = handoff_offline_page(&store, "2026-12-25T10:00:00+08:00").unwrap();

        // Self-contained: no scripts, no <link>, no images, no imported fonts or CSS urls;
        // every URL left in the page is a plain hyperlink the reader may choose to open.
        assert!(html.contains("@media print"));
        assert!(html.contains("name=\"viewport\""));
        assert!(!html.contains("<script"));
        assert!(!html.contains("<link"));
        assert!(!html.contains("<img"));
        assert!(!html.contains(" src="));
        assert!(!html.contains("@import"));
        assert!(!html.contains("url("));
        assert!(html.contains("id=\"dgl-checksum\""));
        // Plain-text URLs (policy sources) stay visible but nothing embeds, frames or submits.
        assert!(!html.contains("<iframe"));
        assert!(!html.contains("<object"));
        assert!(!html.contains("<embed"));
        assert!(!html.contains("<form"));
        assert!(!html.contains("<base"));

        // Self-verifiable: zero the displayed checksum, hash the whole file,
        // and the result must equal the displayed value.
        let marker = "id=\"dgl-checksum\">";
        let start = html.find(marker).unwrap() + marker.len();
        let displayed = &html[start..start + 64];
        assert!(displayed.bytes().all(|b| b.is_ascii_hexdigit()));
        let zeroed = html.replacen(displayed, OFFLINE_CHECKSUM_PLACEHOLDER, 1);
        assert_eq!(hash(zeroed.as_bytes()), displayed);
        let tampered = html.replacen("林建国", "林建X", 1);
        assert_ne!(hash(tampered.as_bytes()), displayed);
        assert!(html.contains("自检方法"));
        assert!(html.contains("sha256sum"));
        let _ = std::fs::remove_file(store.path());
    }

    #[test]
    fn handoff_page_escapes_holder_input_and_marks_boundaries() {
        let store = temp_store("handoff");
        policy::seed_if_empty(&store).unwrap();
        store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO user_profile (id, full_name, created_at, updated_at) VALUES (1, '<script>alert(1)</script>', 'now', 'now')
                     ON CONFLICT(id) DO UPDATE SET full_name=excluded.full_name",
                    [],
                )?;
                conn.execute(
                    "INSERT OR IGNORE INTO platforms (id,name,category) VALUES (1,'支付宝','支付')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO digital_assets (platform_id,category,account_description,created_at,updated_at) VALUES (1,'account','主账号','now','now')",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO heirs (name,relation,phone,email,share_note,is_executor,created_at,updated_at)
                     VALUES ('林若岚','妹妹','13800000000','sister@example.com','<b>先联系我</b>',1,'now','now')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let html = handoff_page(&store, "2026-12-25T10:00:00+08:00").unwrap();
        assert!(html.contains("noindex"));
        assert!(html.contains("width=device-width"));
        assert!(html.contains("不包含任何密码、私钥或恢复码"));
        assert!(html.contains("不构成法律意见"));
        assert!(html.contains("林若岚"));
        assert!(html.contains("主执行人"));
        assert!(html.contains("sister@example.com"));
        assert!(html.contains("&lt;b&gt;先联系我&lt;/b&gt;"));
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("数字遗产报告"));
        assert!(html.contains("办理清单"));
        assert!(html.contains("法律模板"));
        assert!(html.contains("支付宝"));
        assert!(!html.contains("<h1>数字遗产报告</h1>"));
        assert!(html.matches("<div class=\"card\">").count() >= 1);
        assert_eq!(html.matches("<div").count(), html.matches("</div>").count());
        let offline = handoff_offline_page(&store, "2026-12-25T10:00:00+08:00").unwrap();
        assert!(offline.contains("离线家庭交接包"));
        assert!(offline.contains("不会自动更新"));
        assert!(offline.contains("交接包生成时间"));
        assert!(!offline.contains("此链接只读"));
        assert!(!offline.contains("<script"));
        let _ = std::fs::remove_file(store.path());
    }
}
