//! Competition demo mode: a clearly-labelled sample family plus a sandbox
//! trigger that reaches the real family handoff page without an SMTP server.
//! Sample rows live in the normal tables; a flag in app_settings records that
//! the workspace is a demo so real data is never overwritten.

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use digilegacy_domains::handoff::valid_token;
use digilegacy_foundation::PlatformError;

use crate::Application;

const DEMO_MODE_KEY: &str = "demo.mode";
const DEMO_SEEDED_KEY: &str = "demo.seeded_at";
const DEMO_TRIGGERED_KEY: &str = "demo.triggered";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DemoStatus {
    pub demo_mode: bool,
    pub has_data: bool,
    pub seeded_at: String,
    pub triggered: bool,
    pub family_path: String,
    pub holder_name: String,
    pub sample_assets: i64,
    pub sample_heirs: i64,
    pub released_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DemoTriggerResult {
    pub triggered: bool,
    pub released_at: String,
    pub family_path: String,
    pub notifications: i64,
    pub events: i64,
}

fn internal(message: impl Into<String>) -> PlatformError {
    PlatformError::new("INTERNAL", message.into())
}

fn invalid(message: impl Into<String>) -> PlatformError {
    PlatformError::invalid_args(message.into())
}

fn setting(conn: &Connection, key: &str) -> rusqlite::Result<String> {
    Ok(conn
        .query_row(
            "SELECT value FROM app_settings WHERE key=?1",
            [key],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .unwrap_or_default())
}

fn set_setting(conn: &Connection, key: &str, value: &str, now: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO app_settings (key,value,updated_at) VALUES (?1,?2,?3)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
        params![key, value, now],
    )?;
    Ok(())
}

fn count(conn: &Connection, sql: &str) -> rusqlite::Result<i64> {
    conn.query_row(sql, [], |row| row.get(0))
}

/// True when the workspace already holds any user-entered record.
fn has_data(conn: &Connection) -> rusqlite::Result<bool> {
    let profile = count(
        conn,
        "SELECT count(*) FROM user_profile WHERE id=1 AND trim(coalesce(full_name,'')) != ''",
    )?;
    let heirs = count(conn, "SELECT count(*) FROM heirs")?;
    let assets = count(conn, "SELECT count(*) FROM digital_assets")?;
    Ok(profile + heirs + assets > 0)
}

/// Read the plaintext family path out of the latest demo delivery notice.
/// Only demo mode surfaces this value; real workspaces keep tokens in the
/// outbox body only.
fn latest_family_path(conn: &Connection) -> rusqlite::Result<String> {
    let body: Option<String> = conn
        .query_row(
            "SELECT body FROM notification_outbox
             WHERE body LIKE '%/family/%' ORDER BY id DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let Some(body) = body else {
        return Ok(String::new());
    };
    let Some(index) = body.find("/family/") else {
        return Ok(String::new());
    };
    let rest = &body[index + "/family/".len()..];
    let token: String = rest.chars().take(43).collect();
    if valid_token(&token) {
        Ok(format!("/family/{token}"))
    } else {
        Ok(String::new())
    }
}

fn read_status(conn: &Connection) -> rusqlite::Result<DemoStatus> {
    let demo_mode = setting(conn, DEMO_MODE_KEY)? == "sample";
    let seeded_at = setting(conn, DEMO_SEEDED_KEY)?;
    let family_path = if demo_mode {
        latest_family_path(conn)?
    } else {
        String::new()
    };
    let triggered =
        demo_mode && setting(conn, DEMO_TRIGGERED_KEY)? == "1" && !family_path.is_empty();
    let released_at: String = if triggered {
        conn.query_row(
            "SELECT coalesce(triggered_at,'') FROM dms_config WHERE id=1",
            [],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or_default()
    } else {
        String::new()
    };
    let holder_name: String = conn
        .query_row(
            "SELECT coalesce(full_name,'') FROM user_profile WHERE id=1",
            [],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or_default();
    Ok(DemoStatus {
        demo_mode,
        has_data: has_data(conn)?,
        seeded_at,
        triggered,
        family_path,
        holder_name,
        sample_assets: count(
            conn,
            "SELECT count(*) FROM digital_assets WHERE status='active'",
        )?,
        sample_heirs: count(conn, "SELECT count(*) FROM heirs")?,
        released_at,
    })
}

fn clear_workspace(conn: &Connection) -> rusqlite::Result<()> {
    // Audit log is intentionally kept: it is an append-only hash chain and
    // demo actions are audited too.
    for table in [
        "asset_attachments",
        "deliverable_exports",
        "handoff_links",
        "notification_outbox",
        "trigger_events",
        "check_in_log",
        "drill_runs",
        "agent_approvals",
        "agent_run_log",
        "agent_plan_log",
        "llm_usage",
        "heir_recovery",
        "custody_config",
        "imap_seen",
        "review_records",
        "jobs",
        "digital_assets",
        "platforms",
        "heirs",
        "user_profile",
        "dms_config",
    ] {
        conn.execute(&format!("DELETE FROM {table}"), [])?;
    }
    for key in [DEMO_MODE_KEY, DEMO_SEEDED_KEY, DEMO_TRIGGERED_KEY] {
        conn.execute("DELETE FROM app_settings WHERE key=?1", [key])?;
    }
    Ok(())
}

struct SeedAsset<'a> {
    platform: &'a str,
    name: &'a str,
    kind: &'a str,
    value: f64,
    value_status: &'a str,
    beneficiary: &'a str,
    beneficiary_contact: &'a str,
    credential_location: &'a str,
    identifier: &'a str,
    notes: &'a str,
}

fn insert_asset(conn: &Connection, asset: &SeedAsset<'_>, now: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO platforms (name, category) VALUES (?1, 'unknown')",
        [asset.platform],
    )?;
    let platform_id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO digital_assets
         (platform_id, account_identifier, account_description, category, estimated_value,
          value_currency, disposal_method, heir_name, heir_contact, notes, credential_enc,
          credential_location, ownership_share, expires_at, quantity, unit, value_status,
          is_confirmed, created_at, updated_at, status, last_verified_at, source, policy_snapshot_hash)
         VALUES (?1,?2,?3,?4,?5,'CNY','no_action',?6,?7,?8,'',?9,'','','','',?10,0,?11,?11,'active','','manual','')",
        params![
            platform_id,
            asset.identifier,
            asset.name,
            asset.kind,
            asset.value,
            asset.beneficiary,
            asset.beneficiary_contact,
            asset.notes,
            asset.credential_location,
            asset.value_status,
            now,
        ],
    )?;
    Ok(())
}

fn seed(conn: &Connection, now: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO user_profile
         (id, full_name, phone, email, created_at, updated_at, check_in_interval_days, last_check_in, dms_enabled)
         VALUES (1, ?1, ?2, ?3, ?4, ?4, 30, ?4, 1)",
        params![
            "林建国",
            "13800000000",
            "linjianguo@example.com",
            now,
        ],
    )?;
    conn.execute(
        "INSERT INTO heirs (name, relation, phone, email, share_note, is_executor, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 1, 1, ?6, ?6)",
        params![
            "林晓梅",
            "女儿",
            "13800000001",
            "xiaomei.lin@example.com",
            "主要执行人：负责打开领取页、联系家人并办理主要事项",
            now,
        ],
    )?;
    conn.execute(
        "INSERT INTO heirs (name, relation, phone, email, share_note, is_executor, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, '', ?4, 0, 2, ?5, ?5)",
        params![
            "林晓峰",
            "儿子",
            "13800000002",
            "协助整理云端照片与个人博客；邮箱待补充",
            now,
        ],
    )?;
    conn.execute(
        "INSERT INTO dms_config
         (id, enabled, check_in_interval_days, stage1_wait_days, stage2_wait_days, stage3_wait_days,
          last_check_in, paused_until, triggered_at, trigger_stage)
         VALUES (1, 1, 30, 3, 7, 14, ?1, '', '', 0)
         ON CONFLICT(id) DO UPDATE SET
           enabled=1, check_in_interval_days=30, stage1_wait_days=3, stage2_wait_days=7,
           stage3_wait_days=14, last_check_in=excluded.last_check_in, paused_until='',
           triggered_at='', trigger_stage=0",
        params![now],
    )?;

    let executor = "林晓梅";
    let contact = "xiaomei.lin@example.com";
    let assets = [
        SeedAsset {
            platform: "腾讯QQ邮箱",
            name: "家庭邮箱",
            kind: "account",
            value: 1200.0,
            value_status: "market",
            beneficiary: executor,
            beneficiary_contact: contact,
            credential_location: "书房保险柜 · 密码函 B",
            identifier: "linjianguo@example.com",
            notes: "用于接收银行与政务通知；长期未登录可能被回收。",
        },
        SeedAsset {
            platform: "微信",
            name: "微信与聊天记录",
            kind: "account",
            value: 600.0,
            value_status: "market",
            beneficiary: executor,
            beneficiary_contact: contact,
            credential_location: "旧手机（书房第二个抽屉）",
            identifier: "微信号：ljg_1980",
            notes: "旧手机保留登录状态；聊天记录迁移方式见附件。",
        },
        SeedAsset {
            platform: "iCloud 共享相册",
            name: "云端家庭照片",
            kind: "file",
            value: 1800.0,
            value_status: "market",
            beneficiary: "",
            beneficiary_contact: "",
            credential_location: "主卧书桌笔记本 · 第二页",
            identifier: "共享相册链接",
            notes: "2016 年至今的家庭照片与视频，已开启共享相册。",
        },
        SeedAsset {
            platform: "中国银行",
            name: "定期存款",
            kind: "financial",
            value: 180000.0,
            value_status: "market",
            beneficiary: executor,
            beneficiary_contact: contact,
            credential_location: "书房保险柜 · 存单夹",
            identifier: "尾号 4821",
            notes: "三年期整存整取；到期后自动转存。",
        },
        SeedAsset {
            platform: "国家社会保险公共服务平台",
            name: "社保与公积金记录",
            kind: "identity",
            value: 0.0,
            value_status: "unknown",
            beneficiary: executor,
            beneficiary_contact: contact,
            credential_location: "书房保险柜 · 证件袋",
            identifier: "社保卡号后四位 ****",
            notes: "含参保记录与公积金余额，办理继承需到窗口打印。",
        },
        SeedAsset {
            platform: "阿里云",
            name: "个人域名与博客",
            kind: "domain",
            value: 2500.0,
            value_status: "market",
            beneficiary: executor,
            beneficiary_contact: contact,
            credential_location: "书房保险柜 · 域名管理说明",
            identifier: "ljg-notes.cn",
            notes: "个人随笔博客，续费至 2028 年。",
        },
    ];
    for asset in &assets {
        insert_asset(conn, asset, now)?;
    }

    set_setting(conn, DEMO_MODE_KEY, "sample", now)?;
    set_setting(conn, DEMO_SEEDED_KEY, now, now)?;
    conn.execute(
        "DELETE FROM app_settings WHERE key=?1",
        [DEMO_TRIGGERED_KEY],
    )?;
    Ok(())
}

pub fn status(app: &Application) -> Result<DemoStatus, PlatformError> {
    app.store()
        .read(read_status)
        .map_err(|error| internal(error.to_string()))
}

pub fn load(app: &Application) -> Result<DemoStatus, PlatformError> {
    let (is_demo, occupied) = app
        .store()
        .read(|conn| Ok((setting(conn, DEMO_MODE_KEY)? == "sample", has_data(conn)?)))
        .map_err(|error| internal(error.to_string()))?;
    if occupied && !is_demo {
        return Err(invalid(
            "当前已有真实数据。为保护记录，样例家庭只能在空白工作区载入；请先导出备份或重置。",
        ));
    }
    let now = Utc::now().to_rfc3339();
    app.store()
        .write(|conn| {
            let tx = conn.transaction()?;
            if is_demo {
                clear_workspace(&tx)?;
            }
            seed(&tx, &now)?;
            tx.commit()?;
            Ok(())
        })
        .map_err(|error| internal(format!("载入样例家庭失败: {error}")))?;
    app.audit("demo.load", "sample")?;
    status(app)
}

pub fn reset(app: &Application) -> Result<DemoStatus, PlatformError> {
    let demo_mode = app
        .store()
        .read(|conn| setting(conn, DEMO_MODE_KEY).map(|value| value == "sample"))
        .map_err(|error| internal(error.to_string()))?;
    if !demo_mode {
        return Err(invalid(
            "当前不是演示模式；为避免误删真实记录，已拒绝重置。",
        ));
    }
    let now = Utc::now().to_rfc3339();
    app.store()
        .write(|conn| {
            let tx = conn.transaction()?;
            clear_workspace(&tx)?;
            seed(&tx, &now)?;
            tx.commit()?;
            Ok(())
        })
        .map_err(|error| internal(format!("重置演示失败: {error}")))?;
    app.audit("demo.reset", "sample")?;
    status(app)
}

fn current_family_path(app: &Application) -> Result<String, PlatformError> {
    app.store()
        .read(latest_family_path)
        .map_err(|error| internal(error.to_string()))
}

pub fn trigger(app: &Application) -> Result<DemoTriggerResult, PlatformError> {
    let existing = status(app)?;
    if !existing.demo_mode {
        return Err(invalid(
            "只有演示模式可以模拟触发；真实工作区请使用实际的签到与触发链。",
        ));
    }
    if existing.triggered && !existing.family_path.is_empty() {
        let notifications = app
            .store()
            .read(|conn| count(conn, "SELECT count(*) FROM notification_outbox"))
            .map_err(|error| internal(error.to_string()))?;
        let events = app
            .store()
            .read(|conn| count(conn, "SELECT count(*) FROM trigger_events"))
            .map_err(|error| internal(error.to_string()))?;
        return Ok(DemoTriggerResult {
            triggered: true,
            released_at: existing.released_at,
            family_path: existing.family_path,
            notifications,
            events,
        });
    }
    let now = Utc::now().to_rfc3339();
    let now_clone = now.clone();
    app.store()
        .write(|conn| {
            let tx = conn.transaction()?;
            let release_policy = digilegacy_domains::release::load_policy_in(&tx)?;
            let trusted_active = release_policy.enabled && !release_policy.verifiers.is_empty();
            if trusted_active {
                // Trusted release: demo trigger stops at stage 3 and enters
                // verifier confirmation (or continues an existing round).
                tx.execute(
                    "UPDATE dms_config SET enabled=1, triggered_at=?1, trigger_stage=3, paused_until=''
                     WHERE id=1",
                    params![now_clone],
                )?;
                let stages = [
                    (1_i64, "stage1", "演示模式：模拟签到超期，触发链启动"),
                    (2_i64, "stage2", "演示模式：模拟第一等待期结束，进入第二通知阶段"),
                    (3_i64, "stage3", "演示模式：模拟第二等待期结束，进入第三通知阶段"),
                ];
                for (stage, kind, detail) in stages {
                    tx.execute(
                        "INSERT INTO trigger_events (created_at, kind, stage, detail) VALUES (?1,?2,?3,?4)",
                        params![now_clone, kind, stage, detail],
                    )?;
                }
                digilegacy_domains::release::gate_stage4_in(&tx, &now_clone)?;
            } else {
                tx.execute(
                    "UPDATE dms_config SET enabled=1, triggered_at=?1, trigger_stage=4, paused_until=''
                     WHERE id=1",
                    params![now_clone],
                )?;
                let stages = [
                    (1_i64, "stage1", "演示模式：模拟签到超期，触发链启动"),
                    (2_i64, "stage2", "演示模式：模拟第一等待期结束，进入第二通知阶段"),
                    (3_i64, "stage3", "演示模式：模拟第二等待期结束，进入第三通知阶段"),
                    (4_i64, "final", "演示模式：模拟全部等待期结束，进入最终交付阶段"),
                ];
                let mut final_event_id = 0_i64;
                for (stage, kind, detail) in stages {
                    tx.execute(
                        "INSERT INTO trigger_events (created_at, kind, stage, detail) VALUES (?1,?2,?3,?4)",
                        params![now_clone, kind, stage, detail],
                    )?;
                    if stage == 4 {
                        final_event_id = tx.last_insert_rowid();
                    }
                }
                digilegacy_domains::notify::enqueue_final(&tx, &now_clone, final_event_id)?;
            }
            set_setting(&tx, DEMO_TRIGGERED_KEY, "1", &now_clone)?;
            tx.commit()?;
            Ok(())
        })
        .map_err(|error| internal(format!("模拟触发失败: {error}")))?;
    let family_path = current_family_path(app)?;
    let released_at = if family_path.is_empty() {
        String::new()
    } else {
        now.clone()
    };
    app.audit(
        "demo.trigger",
        if family_path.is_empty() {
            "trusted-release-awaiting"
        } else {
            "stage4"
        },
    )?;
    let notifications = app
        .store()
        .read(|conn| count(conn, "SELECT count(*) FROM notification_outbox"))
        .map_err(|error| internal(error.to_string()))?;
    let events = app
        .store()
        .read(|conn| count(conn, "SELECT count(*) FROM trigger_events"))
        .map_err(|error| internal(error.to_string()))?;
    Ok(DemoTriggerResult {
        triggered: !family_path.is_empty(),
        released_at,
        family_path,
        notifications,
        events,
    })
}
