//! Application layer: use cases shared by HTTP, CLI and Agent tools.
//!
//! Entry points own transport permissions; this layer owns command semantics.
//! It reads/writes one Store and never duplicates SQL in an app crate.

#![forbid(unsafe_code)]

use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use digilegacy_domains::{
    approvals, assets, audit, checkup, discovery, notify, overview, plan, policy, runs, usage,
    DomainError,
};
use digilegacy_integrations::{send_smtp, SmtpTarget};
use serde_json::{json, Value};

pub mod attachments;
pub mod builtin_mcp;
pub mod connections_health;
pub mod deliver;
pub mod demo;
pub mod drills;
pub mod handoff;
pub mod harness;
pub mod jobs;
pub mod policy_sync;
pub mod runtime;
pub mod skills_admin;
use digilegacy_foundation::PlatformError;
use digilegacy_security::derive_domain_key;
use digilegacy_security::keyring::FileKeyring;
use digilegacy_store::{anchor, checkpoint, Store};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

const CONNECTION_CONFIG_DOMAIN: &[u8] = b"digilegacy/connection-config/v1";
const UNLOCK_MAX_FAILURES: u32 = 5;
const UNLOCK_WINDOW: Duration = Duration::from_secs(60);
const UNLOCK_BLOCK: Duration = Duration::from_secs(30);

pub const STATUS: &str = "m2-read-write-core";

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct NotificationSendResult {
    configured: bool,
    sent: i64,
    failed: i64,
    pending: i64,
    errors: Vec<String>,
}

fn env_value(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[derive(Debug, Clone)]
enum NotificationTarget {
    Http {
        channel: String,
        url: String,
        token: Option<String>,
    },
    Smtp(SmtpTarget),
}

fn http_notification_target(channel: &str) -> Option<NotificationTarget> {
    let url = match channel {
        "webhook" => env_value("DIGILEGACY_WEBHOOK_URL"),
        "feishu" => env_value("DIGILEGACY_FEISHU_WEBHOOK_URL"),
        "wecom" => env_value("DIGILEGACY_WECOM_WEBHOOK_URL"),
        _ => None,
    }?;
    let token =
        env_value("DIGILEGACY_WEBHOOK_TOKEN").or_else(|| env_value("DIGILEGACY_NOTIFY_TOKEN"));
    Some(NotificationTarget::Http {
        channel: channel.to_string(),
        url,
        token,
    })
}

fn notification_payload(channel: &str, item: &notify::Notification) -> Value {
    let text = format!("【{}】\n{}", item.subject, item.body);
    match channel {
        "feishu" => json!({
            "msg_type": "text",
            "content": { "text": text },
        }),
        "wecom" => json!({
            "msgtype": "text",
            "text": { "content": text },
        }),
        _ => json!({
            "event": "digilegacy.trigger.final",
            "id": item.id,
            "kind": item.kind,
            "recipient": item.recipient,
            "recipientRole": item.recipient_role,
            "subject": item.subject,
            "body": item.body,
            "createdAt": item.created_at,
            "triggerEventId": item.trigger_event_id,
        }),
    }
}

#[derive(Debug)]
struct UnlockGuard {
    failures: u32,
    window_start: Instant,
    blocked_until: Option<Instant>,
}

impl Default for UnlockGuard {
    fn default() -> Self {
        Self {
            failures: 0,
            window_start: Instant::now(),
            blocked_until: None,
        }
    }
}

impl UnlockGuard {
    fn check(&mut self) -> Result<(), PlatformError> {
        if let Some(until) = self.blocked_until {
            if until > Instant::now() {
                let seconds = until.duration_since(Instant::now()).as_secs().max(1);
                return Err(PlatformError::new(
                    "RATE_LIMITED",
                    format!("尝试次数过多，请在 {seconds} 秒后重试"),
                ));
            }
            self.reset();
        }
        if self.window_start.elapsed() > UNLOCK_WINDOW {
            self.failures = 0;
            self.window_start = Instant::now();
        }
        Ok(())
    }

    fn fail(&mut self) -> bool {
        if self.window_start.elapsed() > UNLOCK_WINDOW {
            self.failures = 0;
            self.window_start = Instant::now();
        }
        self.failures += 1;
        if self.failures >= UNLOCK_MAX_FAILURES {
            self.blocked_until = Some(Instant::now() + UNLOCK_BLOCK);
            return true;
        }
        false
    }

    fn reset(&mut self) {
        self.failures = 0;
        self.window_start = Instant::now();
        self.blocked_until = None;
    }
}

#[derive(Clone)]
pub struct Application {
    store: Arc<Store>,
    config_key: Option<Zeroizing<[u8; 32]>>,
    db_key: Option<Zeroizing<[u8; 32]>>,
    unlock_guard: Arc<Mutex<UnlockGuard>>,
}

impl Application {
    pub fn new(store: Arc<Store>) -> Self {
        Self {
            store,
            config_key: None,
            db_key: None,
            unlock_guard: Arc::new(Mutex::new(UnlockGuard::default())),
        }
    }

    /// Test/support constructor for writing encrypted connection config.
    pub fn with_config_key(store: Arc<Store>, key: [u8; 32]) -> Self {
        Self {
            store,
            config_key: Some(Zeroizing::new(key)),
            db_key: None,
            unlock_guard: Arc::new(Mutex::new(UnlockGuard::default())),
        }
    }

    /// Field-encryption key. Once a vault exists the key is derived from the
    /// unlocked session DEK, never from the database key file.
    pub fn config_key(&self) -> Result<Option<Zeroizing<[u8; 32]>>, PlatformError> {
        if self.vault_configured()? {
            let dek = digilegacy_security::vault::get_key()
                .ok_or_else(|| PlatformError::new("VAULT_LOCKED", "保险库未解锁"))?;
            return derive_domain_key(&dek, CONNECTION_CONFIG_DOMAIN)
                .map(Some)
                .map_err(|error| PlatformError::new("INTERNAL", error));
        }
        Ok(self.config_key.clone())
    }

    /// Open the local database from `DIGILEGACY_DB` / `DIGILEGACY_DB_KEY_FILE`.
    /// Both server and CLI use this so a platform process and a CLI process
    /// address the same file/key pair.
    pub fn from_env() -> Result<Self, String> {
        let db_path =
            std::env::var("DIGILEGACY_DB").unwrap_or_else(|_| "data/digilegacy.db".to_string());
        if let Some(parent) = std::path::Path::new(&db_path).parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建数据目录失败: {e}"))?;
        }
        let db_key = std::env::var("DIGILEGACY_DB_KEY_FILE")
            .ok()
            .map(|path| FileKeyring::new(path).load_or_create())
            .transpose()?;
        let db_path_ref = std::path::Path::new(&db_path);
        let checkpoint_root = db_path_ref
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        let restored =
            checkpoint::apply_pending_restore(db_path_ref, checkpoint_root, db_key.as_deref())
                .map_err(|error| format!("恢复检查点失败: {error}"))?;
        let store = match db_key.as_ref() {
            Some(key) => {
                let key_ref: &[u8; 32] = key;
                Store::open(&db_path, Some(key_ref))
            }
            None => Store::open(&db_path, None),
        }
        .map_err(|e| format!("打开数据库失败: {e}"))?;
        let config_key = match std::env::var("DIGILEGACY_CONFIG_KEY_FILE") {
            Ok(path) => Some(FileKeyring::new(path).load_or_create()?),
            Err(_) => db_key
                .as_ref()
                .map(|key| derive_domain_key(key, CONNECTION_CONFIG_DOMAIN))
                .transpose()
                .map_err(|error| format!("派生连接配置密钥失败: {error}"))?,
        };
        let app = Self {
            store: Arc::new(store),
            config_key,
            db_key,
            unlock_guard: Arc::new(Mutex::new(UnlockGuard::default())),
        };
        policy::seed_if_empty(app.store()).map_err(|e| format!("政策库初始化失败: {e}"))?;
        app.seed_environment_connections()?;
        if let Some(pending) = restored {
            let _ = app.audit("backup.restore", &pending.checkpoint_id);
        }
        Ok(app)
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn health(&self) -> Value {
        json!({
            "status": "ok",
            "mode": "m2",
            "version": env!("CARGO_PKG_VERSION"),
            "contracts": digilegacy_contracts::COMMANDS.len(),
            "schemaVersion": self.store.schema_version().unwrap_or(-1),
            "tables": self.store.table_count().unwrap_or(-1),
            "store": format!("{:?}", self.store.state()),
        })
    }

    pub fn dispatch(&self, name: &str, args: Value) -> Result<Value, PlatformError> {
        // A configured vault is a real console lock: only the security lifecycle
        // commands stay reachable until the process session is unlocked.
        if self.vault_configured()?
            && matches!(
                digilegacy_security::session::state(),
                digilegacy_security::VaultState::Locked
            )
            && !matches!(
                name,
                "security.status"
                    | "security.unlock"
                    | "security.recover"
                    | "security.shares.recover"
                    | "security.lock"
            )
        {
            return Err(PlatformError::new(
                "VAULT_LOCKED",
                "保险库已锁定；请先执行 security.unlock",
            ));
        }
        match name {
            "app.overview" => self.overview(),
            "audit.list" => self.audit_list(args),
            "audit.verify" => self.audit_verify(),
            "audit.reanchor" => self.audit_reanchor(),
            "assets.list" => self.assets_list(args),
            "assets.get" => self.assets_get(args),
            "assets.create" => self.assets_create(args),
            "assets.update" => self.assets_update(args),
            "assets.delete" => self.assets_delete(args),
            "assets.discover" => self.assets_discover(args),
            "assets.bulkCreate" => self.assets_bulk_create(args),
            "assets.attachments.list" => self.attachments_list(args),
            "assets.attachments.create" => self.attachments_create(args),
            "assets.attachments.get" => self.attachments_get(args),
            "assets.attachments.delete" => self.attachments_delete(args),
            "plan.get" => self.plan(),
            "plan.profile.set" => self.plan_profile_set(args),
            "plan.heirs.set" => self.plan_heirs_set(args),
            "policies.list" => self.policies_list(args),
            "policies.get" => self.policies_get(args),
            "policies.provenance.set" => self.policies_set_provenance(args),
            "policies.sync" => self.policies_sync(args),
            "policies.candidates.list" => self.policies_candidates_list(args),
            "policies.candidate.decide" => self.policies_candidate_decide(args),
            "trigger.checkin" => self.checkin(),
            "trigger.configure" => self.configure_trigger(args),
            "trigger.evaluate" => self.evaluate_trigger(),
            "trigger.events.list" => self.trigger_events(args),
            "connections.list" => self.connections_list(args),
            "connections.upsert" => self.connections_upsert(args),
            "connections.delete" => self.connections_delete(args),
            "connections.test" => self.connections_test(args),
            "notifications.list" => self.notifications_list(args),
            "notifications.send" => self.notifications_send(args),
            "deliver.export" => self.deliver_export(args),
            "deliver.handoff.list" => self.handoff_status(args),
            "deliver.handoff.revoke" => self.handoff_revoke(args),
            "deliver.handoff.passcode" => self.handoff_set_passcode(args),
            "deliver.release.get" => self.release_status(args),
            "deliver.release.configure" => self.configure_release(args),
            "deliver.claim.get" => self.claim_case(args),
            "deliver.claim.update" => self.claim_update(args),
            "handoff.checkup" => self.handoff_checkup(),
            "demo.status" => demo::status(self).map(|data| json!(data)),
            "demo.load" => demo::load(self).map(|data| json!(data)),
            "demo.reset" => demo::reset(self).map(|data| json!(data)),
            "demo.trigger" => demo::trigger(self).map(|data| json!(data)),
            "diagnostics.export" => self.diagnostics_export(),
            "security.status" => self.security_status(),
            "security.init" => self.security_init_command(args),
            "security.unlock" => self.security_unlock(args),
            "security.recover" => self.security_recover(args),
            "security.shares.create" => self.security_shares_create(args),
            "security.shares.recover" => self.security_shares_recover(args),
            "security.lock" => self.security_lock(),
            "security.checkpoint.list" => self.checkpoints_list(),
            "security.checkpoint.create" => self.checkpoint_create(args),
            "security.checkpoint.verify" => self.checkpoint_verify(args),
            "security.checkpoint.drill" => self.checkpoint_drill(args),
            "security.checkpoint.restore" => self.checkpoint_restore(args),
            "security.checkpoint.export" => self.checkpoint_export(args),
            "security.checkpoint.import" => self.checkpoint_import(args),
            "agent.runs.list" => self.runs_list(args),
            "agent.usage.summary" => self.usage_summary(args),
            "agent.runs.get" => self.runs_get(args),
            "agent.runs.start" => self.runs_start(args),
            "agent.runs.plan" => runtime::plan(self, args),
            "agent.runs.cancel" => runtime::cancel(self, args),
            "agent.runs.retry" => runtime::retry(self, args),
            "agent.approvals.list" => self.approvals_list(args),
            "agent.approvals.decide" => self.approvals_decide(args),
            "agent.harness.status" => harness::status(self).map(|data| json!(data)),
            "skills.list" => self.skills_list(args),
            "skills.upsert" => self.skills_upsert(args),
            "skills.delete" => self.skills_delete(args),
            "drills.list" => self.drills_list(args),
            "drills.record" => self.drills_record(args),
            "jobs.get" => self.jobs_get(args),
            "jobs.cancel" => self.jobs_cancel(args),
            other => Err(PlatformError::unsupported(other)),
        }
    }

    pub fn overview(&self) -> Result<Value, PlatformError> {
        overview::get(&self.store)
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn handoff_checkup(&self) -> Result<Value, PlatformError> {
        checkup::run(&self.store)
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn plan_profile_set(&self, args: Value) -> Result<Value, PlatformError> {
        let input: plan::ProfileInput = parse(args)?;
        plan::set_profile(&self.store, &input)
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn plan_heirs_set(&self, args: Value) -> Result<Value, PlatformError> {
        let input: plan::HeirsInput = parse(args)?;
        plan::set_heirs(&self.store, &input)
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn assets_list(&self, args: Value) -> Result<Value, PlatformError> {
        let input: assets::ListInput = parse(args)?;
        assets::list(&self.store, &input)
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn assets_get(&self, args: Value) -> Result<Value, PlatformError> {
        let id = args
            .get("id")
            .and_then(|v| {
                v.as_str()
                    .map(ToOwned::to_owned)
                    .or_else(|| Some(v.to_string()))
            })
            .ok_or_else(|| PlatformError::invalid_args("缺少 id"))?;
        assets::get(&self.store, id.trim_matches('"'))
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn assets_create(&self, args: Value) -> Result<Value, PlatformError> {
        let input: assets::Mutation = parse(args)?;
        let asset = assets::create(&self.store, &input).map_err(map_domain)?;
        self.audit("asset.create", &asset.id)?;
        Ok(json!(asset))
    }

    pub fn assets_update(&self, args: Value) -> Result<Value, PlatformError> {
        let input: assets::Mutation = parse(args)?;
        let asset = assets::update(&self.store, &input).map_err(map_domain)?;
        self.audit("asset.update", &asset.id)?;
        Ok(json!(asset))
    }

    pub fn assets_delete(&self, args: Value) -> Result<Value, PlatformError> {
        let input: assets::DeleteInput = parse(args)?;
        if !input.confirm {
            return Err(PlatformError::new(
                "INVALID_ARGS",
                "物理删除不可撤销，必须传 confirm: true",
            ));
        }
        let result = assets::delete(&self.store, &input.id).map_err(map_domain)?;
        self.audit("asset.delete", &result.id)?;
        Ok(json!(result))
    }

    pub fn assets_discover(&self, args: Value) -> Result<Value, PlatformError> {
        let input: discovery::DiscoverInput = parse(args)?;
        discovery::discover(&self.store, &input)
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn assets_bulk_create(&self, args: Value) -> Result<Value, PlatformError> {
        let input: assets::BulkCreateInput = parse(args)?;
        let result = assets::bulk_create(&self.store, &input).map_err(map_domain)?;
        self.audit(
            "assets.bulk_create",
            &format!("created={};skipped={}", result.created, result.skipped),
        )?;
        Ok(json!(result))
    }

    pub fn plan(&self) -> Result<Value, PlatformError> {
        plan::get(&self.store)
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn policies_list(&self, args: Value) -> Result<Value, PlatformError> {
        let input: policy::ListInput = parse(args)?;
        policy::list(&self.store, &input)
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn policies_get(&self, args: Value) -> Result<Value, PlatformError> {
        let id = args
            .get("id")
            .and_then(|v| {
                v.as_str()
                    .map(ToOwned::to_owned)
                    .or_else(|| Some(v.to_string()))
            })
            .ok_or_else(|| PlatformError::invalid_args("缺少 id"))?;
        policy::get(&self.store, id.trim_matches('"'))
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn approvals_list(&self, args: Value) -> Result<Value, PlatformError> {
        let input: approvals::ListInput = parse(args)?;
        let page = approvals::list(&self.store, &input).map_err(map_domain)?;
        Ok(json!(page))
    }

    pub fn approvals_decide(&self, args: Value) -> Result<Value, PlatformError> {
        let input: approvals::DecideInput = parse(args)?;
        let approval = approvals::decide(&self.store, &input).map_err(map_domain)?;
        self.audit("agent.approval.decide", &approval.id)?;
        if input.background {
            let job_id = jobs::enqueue(
                &self.store,
                "agent.resume",
                json!({ "approvalId": approval.id }),
            )?;
            self.audit("agent.job.enqueue", &job_id)?;
            let mut value = json!(approval);
            value["jobId"] = json!(job_id);
            return Ok(value);
        }
        runtime::resume(self, &approval)?;
        Ok(json!(approval))
    }

    pub fn jobs_cancel(&self, args: Value) -> Result<Value, PlatformError> {
        let id = args
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| PlatformError::invalid_args("缺少 id"))?;
        let detail = jobs::cancel(&self.store, id)?;
        self.audit("job.cancel", id)?;
        Ok(json!(detail))
    }

    pub fn jobs_get(&self, args: Value) -> Result<Value, PlatformError> {
        let id = args
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| PlatformError::invalid_args("缺少 id"))?;
        jobs::get(&self.store, id).map(|detail| json!(detail))
    }

    pub fn audit_list(&self, args: Value) -> Result<Value, PlatformError> {
        let input: audit::ListInput = parse(args)?;
        let page = audit::page(&self.store, &input).map_err(map_domain)?;
        Ok(json!(page))
    }

    /// Where the audit anchor lives: next to the live database only. An
    /// in-memory store has no anchor to persist, so verification is chain-only.
    fn audit_anchor_dir(&self) -> Option<&Path> {
        if self.store.path() == Path::new(":memory:") {
            None
        } else {
            Some(self.checkpoint_root())
        }
    }

    /// Verify the audit hash chain and settle the anchor (after immudb's
    /// client state file): the first clean run anchors the head, later runs
    /// advance it, and a chain whose anchored entry disappeared or changed is
    /// reported as `rollback` without touching the stored anchor.
    pub fn audit_verify(&self) -> Result<Value, PlatformError> {
        let verified_at = chrono::Utc::now().to_rfc3339();
        let verification = self
            .store
            .verify_audit_chain()
            .map_err(|e| map_domain(DomainError::Store(e)))?;
        let head = self
            .store
            .audit_head()
            .map_err(|e| map_domain(DomainError::Store(e)))?;
        let (head_id, head_hash) = match &head {
            Some((id, hash)) => (id.to_string(), hash.clone()),
            None => (String::new(), String::new()),
        };
        let mut valid = verification.valid;
        let mut status = "none";
        let mut anchor_id: Option<String> = None;
        let mut anchor_hash: Option<String> = None;
        let mut anchor_verified_at: Option<String> = None;
        if verification.valid {
            if let (Some(dir), Some((head_id_num, head_hash_value))) =
                (self.audit_anchor_dir(), &head)
            {
                match anchor::read_anchor(dir) {
                    None => {
                        let fresh = anchor::AuditAnchor {
                            id: *head_id_num,
                            hash: head_hash_value.clone(),
                            verified_at: verified_at.clone(),
                        };
                        anchor::write_anchor(dir, &fresh).map_err(anchor_write_error)?;
                        status = "created";
                        anchor_id = Some(head_id_num.to_string());
                        anchor_hash = Some(head_hash_value.clone());
                        anchor_verified_at = Some(verified_at.clone());
                    }
                    Some(previous) => {
                        let stored = self
                            .store
                            .audit_hash_at(previous.id)
                            .map_err(|e| map_domain(DomainError::Store(e)))?;
                        if stored.as_deref() != Some(previous.hash.as_str()) {
                            // The anchored entry is gone or differs: rollback or rewrite.
                            status = "rollback";
                            valid = false;
                            anchor_id = Some(previous.id.to_string());
                            anchor_hash = Some(previous.hash.clone());
                            anchor_verified_at = Some(previous.verified_at.clone());
                        } else if previous.id == *head_id_num {
                            status = "ok";
                            anchor_id = Some(previous.id.to_string());
                            anchor_hash = Some(previous.hash.clone());
                            anchor_verified_at = Some(previous.verified_at.clone());
                        } else {
                            let next = anchor::AuditAnchor {
                                id: *head_id_num,
                                hash: head_hash_value.clone(),
                                verified_at: verified_at.clone(),
                            };
                            anchor::write_anchor(dir, &next).map_err(anchor_write_error)?;
                            status = "advanced";
                            anchor_id = Some(head_id_num.to_string());
                            anchor_hash = Some(head_hash_value.clone());
                            anchor_verified_at = Some(verified_at.clone());
                        }
                    }
                }
            }
        }
        Ok(json!({
            "valid": valid,
            "chainValid": verification.valid,
            "checked": verification.checked,
            "brokenAt": verification.broken_at.map(|id| id.to_string()),
            "headId": head_id,
            "headHash": head_hash,
            "anchorStatus": status,
            "anchorId": anchor_id,
            "anchorHash": anchor_hash,
            "anchorVerifiedAt": anchor_verified_at,
            "verifiedAt": verified_at,
        }))
    }

    /// Accept the current chain head as the new anchor after a deliberate
    /// restore. Refuses when the chain itself is broken.
    pub fn audit_reanchor(&self) -> Result<Value, PlatformError> {
        let verification = self
            .store
            .verify_audit_chain()
            .map_err(|e| map_domain(DomainError::Store(e)))?;
        if !verification.valid {
            return Err(PlatformError::new(
                "CONFLICT",
                "审计链自身已断裂，不能重新锚定；请先排查被改写的记录",
            ));
        }
        let Some(dir) = self.audit_anchor_dir() else {
            return Err(PlatformError::new(
                "CONFLICT",
                "内存数据库没有可持久化的审计锚点",
            ));
        };
        let previous = anchor::read_anchor(dir);
        let note = match &previous {
            Some(prev) => format!(
                "previous=#{} hash={}…",
                prev.id,
                &prev.hash[..prev.hash.len().min(12)]
            ),
            None => "previous=none".to_string(),
        };
        self.audit("audit.reanchor", &note)?;
        let Some((head_id, head_hash)) = self
            .store
            .audit_head()
            .map_err(|e| map_domain(DomainError::Store(e)))?
        else {
            return Err(PlatformError::new(
                "CONFLICT",
                "审计链为空，没有可锚定的链头",
            ));
        };
        let verified_at = chrono::Utc::now().to_rfc3339();
        let fresh = anchor::AuditAnchor {
            id: head_id,
            hash: head_hash.clone(),
            verified_at: verified_at.clone(),
        };
        anchor::write_anchor(dir, &fresh).map_err(anchor_write_error)?;
        Ok(json!({
            "valid": true,
            "chainValid": true,
            "checked": verification.checked,
            "brokenAt": Value::Null,
            "headId": head_id.to_string(),
            "headHash": head_hash,
            "anchorStatus": "reanchored",
            "anchorId": head_id.to_string(),
            "anchorHash": fresh.hash,
            "anchorVerifiedAt": verified_at,
            "verifiedAt": verified_at,
        }))
    }

    pub fn policies_set_provenance(&self, args: Value) -> Result<Value, PlatformError> {
        let input: policy::ProvenanceInput = parse(args)?;
        let updated = policy::set_provenance(&self.store, &input).map_err(map_domain)?;
        self.audit("policy.provenance.set", &updated.id)?;
        Ok(json!(updated))
    }

    pub fn checkin(&self) -> Result<Value, PlatformError> {
        self.checkin_with(None)
    }

    /// 邮件签到链接：令牌必须与 `app_settings` 里的摘要一致才执行签到，
    /// 成功后令牌立即作废（与 lastsignal 的一次性 checkin token 相同思路）。
    pub fn checkin_via_token(&self, token: &str) -> Result<Value, PlatformError> {
        self.checkin_with(Some(token))
    }

    /// 只读检查签到链接当前是否有效（GET 页面用，不改变状态）。
    pub fn checkin_link_state(&self, token: &str) -> Result<Value, PlatformError> {
        let valid = self
            .store
            .read(|conn| digilegacy_domains::checkin::verify_token(conn, token))
            .map_err(|error| PlatformError::new("INTERNAL", error.to_string()))?;
        Ok(json!({ "valid": valid }))
    }

    fn checkin_with(&self, token: Option<&str>) -> Result<Value, PlatformError> {
        let now = chrono::Utc::now();
        let interval = self
            .store
            .read(|conn| {
                conn.query_row(
                    "SELECT check_in_interval_days FROM dms_config WHERE id=1",
                    [],
                    |r| r.get::<_, i64>(0),
                )
            })
            .unwrap_or(30);
        let checked = now.to_rfc3339();
        let next = (now + chrono::Duration::days(interval)).to_rfc3339();
        let revoked = self
            .store
            .write(|conn| {
                let tx = conn.transaction()?;
                if let Some(token) = token {
                    if !digilegacy_domains::checkin::verify_token(&tx, token)? {
                        return Ok(None);
                    }
                }
                tx.execute(
                    "INSERT INTO check_in_log (checked_at, status, note) VALUES (?1,'ok','')",
                    [&checked],
                )?;
                tx.execute(
                    "UPDATE dms_config SET last_check_in=?1, triggered_at='', trigger_stage=0 WHERE id=1",
                    [&checked],
                )?;
                tx.execute(
                    "INSERT INTO trigger_events (created_at, kind, stage, detail) VALUES (?1,'checkin',0,'签到，重置触发计时')",
                    [&checked],
                )?;
                let revoked = digilegacy_domains::handoff::revoke_all_in(&tx, &checked)?;
                digilegacy_domains::release::reset_round_in(&tx, &checked, true)?;
                digilegacy_domains::checkin::clear_token(&tx)?;
                tx.commit()?;
                Ok(Some(revoked))
            })
            .map_err(|e| PlatformError::new("INTERNAL", e.to_string()))?;
        let Some(revoked) = revoked else {
            return Err(PlatformError::new(
                "INVALID_ARGS",
                "签到链接无效或已失效，请登录控制台完成签到",
            ));
        };
        self.audit(
            "trigger.checkin",
            if token.is_some() {
                "via=email_link"
            } else {
                ""
            },
        )?;
        if revoked > 0 {
            self.audit(
                "deliver.handoff.revoke",
                &format!("by=checkin;revoked={revoked}"),
            )?;
        }
        Ok(json!({
            "checkedInAt": checked,
            "nextCheckAt": next,
            "status": "ok",
        }))
    }

    pub fn configure_trigger(&self, args: Value) -> Result<Value, PlatformError> {
        let input: plan::ConfigureInput = parse(args)?;
        let trigger = plan::configure(&self.store, &input).map_err(map_domain)?;
        self.audit(
            "trigger.configure",
            &format!(
                "enabled={};days={};status={}",
                input
                    .enabled
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                input
                    .days
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                trigger.status
            ),
        )?;
        Ok(json!(trigger))
    }

    pub fn evaluate_trigger(&self) -> Result<Value, PlatformError> {
        let trigger = plan::evaluate(&self.store).map_err(map_domain)?;
        self.audit(
            "trigger.evaluate",
            &format!("status={};stage={}", trigger.status, trigger.stage),
        )?;
        Ok(json!(trigger))
    }

    /// Scheduler tick: evaluate silently, audit only when state actually changes.
    pub fn trigger_tick(&self) {
        let before = plan::get(&self.store).map(|plan| plan.trigger);
        let after = plan::evaluate(&self.store);
        if let (Ok(before), Ok(after)) = (before, after) {
            if before.status != after.status || before.stage != after.stage {
                let _ = self.audit(
                    "trigger.evaluate.auto",
                    &format!("status={};stage={}", after.status, after.stage),
                );
            }
        }
    }

    /// Start the 30-minute DMS scheduler; the server owns one process-wide loop.
    pub fn spawn_trigger_worker(&self) {
        let app = self.clone();
        std::thread::spawn(move || loop {
            app.trigger_tick();
            std::thread::sleep(std::time::Duration::from_secs(1800));
        });
    }

    pub fn trigger_events(&self, args: Value) -> Result<Value, PlatformError> {
        let input: plan::EventsInput = parse(args)?;
        plan::events(&self.store, &input)
            .map(|page| json!(page))
            .map_err(map_domain)
    }

    pub fn notifications_list(&self, args: Value) -> Result<Value, PlatformError> {
        let input: notify::ListInput = parse(args)?;
        notify::list(&self.store, &input)
            .map(|page| json!(page))
            .map_err(map_domain)
    }

    fn pending_notification_count(&self) -> i64 {
        notify::list(
            &self.store,
            &notify::ListInput {
                status: Some("pending".to_string()),
                cursor: None,
                limit: Some(1),
            },
        )
        .map(|page| page.total)
        .unwrap_or(0)
    }

    /// Flush pending notifications through the configured channel.
    /// The outbox is always authoritative; a failed send stays visible.
    pub fn notifications_send(&self, args: Value) -> Result<Value, PlatformError> {
        let retried = if args
            .get("retryFailed")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            notify::retry_failed(&self.store).map_err(map_domain)?
        } else {
            0
        };
        let result = self.deliver_notifications();
        if result.configured {
            self.audit(
                "notification.send",
                &format!(
                    "sent={};failed={};retried={retried}",
                    result.sent, result.failed
                ),
            )?;
        }
        Ok(json!(result))
    }

    fn notification_target(&self) -> Result<Option<NotificationTarget>, PlatformError> {
        let explicit =
            env_value("DIGILEGACY_NOTIFY_CHANNEL").map(|value| value.to_ascii_lowercase());
        if let Some(channel) = explicit.as_deref() {
            return match channel {
                "smtp" => Ok(self
                    .smtp_notification_target()?
                    .map(NotificationTarget::Smtp)),
                "webhook" | "feishu" | "wecom" => {
                    if let Some((url, token)) = self.saved_http_notification_target(channel)? {
                        return Ok(Some(NotificationTarget::Http {
                            channel: channel.to_string(),
                            url,
                            token,
                        }));
                    }
                    Ok(http_notification_target(channel))
                }
                _ => Ok(None),
            };
        }
        for channel in ["feishu", "wecom", "webhook"] {
            if let Some((url, token)) = self.saved_http_notification_target(channel)? {
                return Ok(Some(NotificationTarget::Http {
                    channel: channel.to_string(),
                    url,
                    token,
                }));
            }
            if let Some(target) = http_notification_target(channel) {
                return Ok(Some(target));
            }
        }
        if let Some(smtp) = self.smtp_notification_target()? {
            return Ok(Some(NotificationTarget::Smtp(smtp)));
        }
        Ok(None)
    }

    fn deliver_notifications(&self) -> NotificationSendResult {
        let pending = match notify::pending(&self.store) {
            Ok(items) => items,
            Err(error) => {
                return NotificationSendResult {
                    configured: false,
                    sent: 0,
                    failed: 0,
                    pending: 0,
                    errors: vec![error.to_string()],
                }
            }
        };
        let target = match self.notification_target() {
            Ok(Some(target)) => target,
            Ok(None) => {
                return NotificationSendResult {
                    configured: false,
                    sent: 0,
                    failed: 0,
                    pending: pending.len() as i64,
                    errors: vec![],
                }
            }
            Err(error) => {
                return NotificationSendResult {
                    configured: true,
                    sent: 0,
                    failed: 0,
                    pending: pending.len() as i64,
                    errors: vec![format!("{}: {}", error.code, error.message)],
                }
            }
        };
        let mut sent = 0;
        let mut failed = 0;
        let mut errors = Vec::new();
        match target {
            NotificationTarget::Http {
                channel,
                url,
                token,
            } => {
                let client = match reqwest::blocking::Client::builder()
                    .timeout(std::time::Duration::from_secs(5))
                    .build()
                {
                    Ok(client) => client,
                    Err(error) => {
                        return NotificationSendResult {
                            configured: true,
                            sent: 0,
                            failed: 0,
                            pending: pending.len() as i64,
                            errors: vec![error.to_string()],
                        }
                    }
                };
                for item in pending {
                    let payload = notification_payload(&channel, &item);
                    let mut request = client.post(&url).json(&payload);
                    if let Some(token) = token.as_deref().filter(|value| !value.is_empty()) {
                        request = request.bearer_auth(token);
                    }
                    match request.send() {
                        Ok(response) if response.status().is_success() => {
                            let _ = notify::mark_sent(&self.store, &item.id);
                            sent += 1;
                        }
                        Ok(response) => {
                            let message = format!("HTTP {}", response.status());
                            let _ = notify::mark_failed(&self.store, &item.id, &message);
                            failed += 1;
                            errors.push(format!("{}: {}", item.id, message));
                        }
                        Err(error) => {
                            let _ = notify::mark_failed(&self.store, &item.id, &error.to_string());
                            failed += 1;
                            errors.push(format!("{}: {}", item.id, error));
                        }
                    }
                }
            }
            NotificationTarget::Smtp(smtp) => {
                for item in pending {
                    match send_smtp(&smtp, &item.recipient, &item.subject, &item.body) {
                        Ok(()) => {
                            let _ = notify::mark_sent(&self.store, &item.id);
                            sent += 1;
                        }
                        Err(error) => {
                            let message = error.chars().take(300).collect::<String>();
                            let _ = notify::mark_failed(&self.store, &item.id, &message);
                            failed += 1;
                            errors.push(format!("{}: {}", item.id, message));
                        }
                    }
                }
            }
        }
        let remaining = self.pending_notification_count();
        NotificationSendResult {
            configured: true,
            sent,
            failed,
            pending: remaining,
            errors,
        }
    }

    /// Background tick for the outbox. It does nothing until a channel is set.
    pub fn notification_tick(&self) {
        let result = self.deliver_notifications();
        if result.configured && (result.sent > 0 || result.failed > 0) {
            let _ = self.audit(
                "notification.send.auto",
                &format!("sent={};failed={}", result.sent, result.failed),
            );
        }
    }

    pub fn spawn_notification_worker(&self) {
        let app = self.clone();
        std::thread::spawn(move || loop {
            app.notification_tick();
            std::thread::sleep(std::time::Duration::from_secs(60));
        });
    }

    pub fn deliver_export(&self, args: Value) -> Result<Value, PlatformError> {
        let kind = args
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| PlatformError::invalid_args("缺少 kind"))?;
        let locale = args
            .get("locale")
            .and_then(Value::as_str)
            .unwrap_or("zh-CN");
        let wait = args.get("wait").and_then(Value::as_bool).unwrap_or(true);
        if wait {
            let result = deliver::export(&self.store, kind, locale)?;
            self.audit("deliver.export", result["jobId"].as_str().unwrap_or(""))?;
            return Ok(result);
        }
        let job_id = deliver::enqueue(&self.store, kind, locale)?;
        self.audit("deliver.export", &job_id)?;
        Ok(json!({
            "jobId": job_id,
            "status": "queued",
            "progress": 0.0,
            "downloadUrl": format!("/api/v1/exports/{job_id}"),
        }))
    }

    pub fn read_export(&self, job_id: &str) -> Result<(String, Vec<u8>), PlatformError> {
        deliver::read_export(&self.store, job_id)
    }

    pub fn runs_get(&self, args: Value) -> Result<Value, PlatformError> {
        let id = args
            .get("id")
            .and_then(|v| {
                v.as_str()
                    .map(ToOwned::to_owned)
                    .or_else(|| Some(v.to_string()))
            })
            .ok_or_else(|| PlatformError::invalid_args("缺少 id"))?;
        let id = id.trim_matches('"');
        runs::get(&self.store, id)
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn runs_start(&self, args: Value) -> Result<Value, PlatformError> {
        runtime::start(self, args)
    }

    pub fn usage_summary(&self, args: Value) -> Result<Value, PlatformError> {
        let input: usage::SummaryInput = parse(args)?;
        usage::summary(&self.store, input.days.unwrap_or(30))
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    pub fn runs_list(&self, args: Value) -> Result<Value, PlatformError> {
        let status = args
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("all")
            .to_string();
        let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(20);
        runs::list(&self.store, &status, limit)
            .map(|data| json!(data))
            .map_err(map_domain)
    }

    /// Create an authenticated checkpoint next to the live database.
    ///
    /// This is a local privileged command: the CLI passes the database key so
    /// the manifest gets an HMAC, and the audit log records `backup.create`.
    pub fn security_checkpoint(&self, label: &str) -> Result<Value, PlatformError> {
        let meta = checkpoint::create_checkpoint(
            &self.store,
            self.checkpoint_root(),
            label,
            false,
            self.db_key.as_deref(),
        )
        .map_err(|error| PlatformError::new("INTERNAL", format!("创建检查点失败: {error}")))?;
        self.audit("backup.create", &meta.id)?;
        Ok(json!(meta))
    }

    pub fn security_checkpoints(&self) -> Result<Value, PlatformError> {
        Ok(json!(checkpoint::list_checkpoints(self.checkpoint_root())))
    }

    pub fn security_verify_checkpoint(&self, id: &str) -> Result<Value, PlatformError> {
        let meta = checkpoint::list_checkpoints(self.checkpoint_root())
            .into_iter()
            .find(|item| item.id == id)
            .ok_or_else(|| PlatformError::invalid_args("检查点不存在"))?;
        checkpoint::verify_checkpoint(&meta, self.db_key.as_deref())
            .map_err(|error| PlatformError::new("INTERNAL", format!("校验检查点失败: {error}")))?;
        Ok(json!({
            "verified": true,
            "id": meta.id,
            "schemaVersion": meta.schema_version,
            "createdAt": meta.created_at,
        }))
    }

    /// Restore a checkpoint into a throw-away directory, open it, and check
    /// integrity + the audit chain there. The live database is never touched,
    /// so the drill can run while the server is serving requests.
    pub fn checkpoint_drill(&self, args: Value) -> Result<Value, PlatformError> {
        let id = checkpoint_id(&args)?;
        let meta = self.find_checkpoint(&id)?;
        checkpoint::verify_checkpoint(&meta, self.db_key.as_deref())
            .map_err(|error| PlatformError::new("INTERNAL", format!("校验检查点失败: {error}")))?;
        let stamp = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
        let dir =
            std::env::temp_dir().join(format!("digilegacy-drill-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&dir)
            .map_err(|e| PlatformError::new("IO", format!("创建演练目录失败: {e}")))?;
        let target = dir.join("restored.db");
        let outcome = (|| -> Result<Value, PlatformError> {
            checkpoint::restore_checkpoint(&meta, &target, self.db_key.as_deref()).map_err(
                |error| PlatformError::new("INTERNAL", format!("恢复检查点失败: {error}")),
            )?;
            let restored = Store::open(&target, self.db_key.as_deref()).map_err(|error| {
                PlatformError::new("INTERNAL", format!("打开恢复后的数据库失败: {error}"))
            })?;
            let integrity = restored
                .integrity_check()
                .map_err(|e| map_domain(DomainError::Store(e)))?;
            let schema_version = restored
                .schema_version()
                .map_err(|e| map_domain(DomainError::Store(e)))?;
            let tables = restored
                .table_count()
                .map_err(|e| map_domain(DomainError::Store(e)))?;
            let audit = restored
                .verify_audit_chain()
                .map_err(|e| map_domain(DomainError::Store(e)))?;
            let audit_head = restored
                .audit_head()
                .map_err(|e| map_domain(DomainError::Store(e)))?
                .map(|(_, hash)| hash)
                .unwrap_or_default();
            let ok = integrity == "ok" && audit.valid;
            Ok(json!({
                "id": meta.id,
                "ok": ok,
                "integrity": integrity,
                "schemaVersion": schema_version,
                "tables": tables,
                "auditValid": audit.valid,
                "auditChecked": audit.checked,
                "auditHead": audit_head,
            }))
        })();
        let _ = std::fs::remove_dir_all(&dir);
        outcome
    }

    fn checkpoint_root(&self) -> &Path {
        self.store
            .path()
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    }

    fn find_checkpoint(&self, id: &str) -> Result<checkpoint::CheckpointMeta, PlatformError> {
        let id = id.trim();
        if id.is_empty() {
            return Err(PlatformError::invalid_args("检查点 id 不能为空"));
        }
        checkpoint::list_checkpoints(self.checkpoint_root())
            .into_iter()
            .find(|item| item.id == id)
            .ok_or_else(|| PlatformError::not_found("检查点"))
    }

    pub fn checkpoints_list(&self) -> Result<Value, PlatformError> {
        let items: Vec<Value> = checkpoint::list_checkpoints(self.checkpoint_root())
            .into_iter()
            .map(|meta| checkpoint_summary(&meta))
            .collect();
        let pending_restore =
            checkpoint::pending_restore(self.checkpoint_root()).and_then(|pending| {
                self.find_checkpoint(&pending.checkpoint_id)
                    .ok()
                    .map(|meta| {
                        json!({
                            "scheduled": true,
                            "restartRequired": true,
                            "checkpointId": meta.id,
                            "label": meta.label,
                            "createdAt": meta.created_at,
                            "schemaVersion": meta.schema_version,
                        })
                    })
            });
        Ok(json!({
            "total": items.len(),
            "items": items,
            "pendingRestore": pending_restore,
        }))
    }

    pub fn checkpoint_create(&self, args: Value) -> Result<Value, PlatformError> {
        let label = args
            .get("label")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if label.is_empty() {
            return Err(PlatformError::invalid_args("检查点标签不能为空"));
        }
        if label.chars().count() > 80 {
            return Err(PlatformError::invalid_args("检查点标签不能超过 80 个字符"));
        }
        let meta = self.security_checkpoint(label)?;
        Ok(checkpoint_summary_value(&meta))
    }

    pub fn checkpoint_verify(&self, args: Value) -> Result<Value, PlatformError> {
        let id = checkpoint_id(&args)?;
        let meta = self.find_checkpoint(&id)?;
        checkpoint::verify_checkpoint(&meta, self.db_key.as_deref())
            .map_err(|error| PlatformError::new("INTERNAL", format!("校验检查点失败: {error}")))?;
        Ok(json!({
            "verified": true,
            "id": meta.id,
            "schemaVersion": meta.schema_version,
            "createdAt": meta.created_at,
        }))
    }

    pub fn checkpoint_restore(&self, args: Value) -> Result<Value, PlatformError> {
        let id = checkpoint_id(&args)?;
        let meta = self.find_checkpoint(&id)?;
        checkpoint::verify_checkpoint(&meta, self.db_key.as_deref())
            .map_err(|error| PlatformError::new("INTERNAL", format!("校验检查点失败: {error}")))?;
        let pending = checkpoint::schedule_restore(&meta, self.checkpoint_root())
            .map_err(|error| PlatformError::new("INTERNAL", format!("安排恢复失败: {error}")))?;
        self.audit(
            "backup.restore.schedule",
            &format!("id={}", pending.checkpoint_id),
        )?;
        Ok(json!({
            "scheduled": true,
            "restartRequired": true,
            "checkpointId": meta.id,
            "label": meta.label,
            "createdAt": meta.created_at,
            "schemaVersion": meta.schema_version,
        }))
    }

    /// Validate an exported JSON backup package, import it as a local
    /// checkpoint and schedule a restore for the next service start.
    pub fn checkpoint_import(&self, args: Value) -> Result<Value, PlatformError> {
        const MAX_IMPORT_BYTES: usize = 128 * 1024 * 1024;
        let manifest_value = args
            .get("manifest")
            .cloned()
            .ok_or_else(|| PlatformError::invalid_args("缺少备份清单 manifest"))?;
        let manifest: digilegacy_security::backup::BackupManifest =
            serde_json::from_value(manifest_value).map_err(|error| {
                PlatformError::invalid_args(format!("备份清单格式无效: {error}"))
            })?;
        let database_base64 = args
            .get("databaseBase64")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| PlatformError::invalid_args("缺少 databaseBase64"))?;
        let db_bytes = BASE64_STANDARD
            .decode(database_base64)
            .map_err(|_| PlatformError::invalid_args("databaseBase64 不是有效的 Base64"))?;
        if db_bytes.is_empty() || db_bytes.len() > MAX_IMPORT_BYTES {
            return Err(PlatformError::invalid_args(
                "备份数据库为空或超过 128 MB 上限",
            ));
        }
        let current_schema = self
            .store()
            .schema_version()
            .map_err(|error| PlatformError::new("INTERNAL", error.to_string()))?;
        if manifest.schema_version != current_schema {
            return Err(PlatformError::invalid_args(format!(
                "备份 schema v{} 与当前 schema v{current_schema} 不一致，不能直接导入",
                manifest.schema_version
            )));
        }
        let file_name = args
            .get("fileName")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("备份.json");
        let label = args
            .get("label")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("导入：{file_name}"));
        let meta = checkpoint::import_checkpoint(
            self.checkpoint_root(),
            &manifest,
            &db_bytes,
            &label,
            self.db_key.as_deref(),
        )
        .map_err(|error| PlatformError::invalid_args(format!("导入备份失败: {error}")))?;
        let pending = checkpoint::schedule_restore(&meta, self.checkpoint_root())
            .map_err(|error| PlatformError::new("INTERNAL", format!("安排恢复失败: {error}")))?;
        self.audit(
            "backup.import",
            &format!("id={};scheduled={}", meta.id, pending.checkpoint_id),
        )?;
        Ok(json!({
            "scheduled": true,
            "restartRequired": true,
            "checkpointId": meta.id,
            "label": meta.label,
            "createdAt": meta.created_at,
            "schemaVersion": meta.schema_version,
        }))
    }

    pub fn checkpoint_export(&self, args: Value) -> Result<Value, PlatformError> {
        let id = checkpoint_id(&args)?;
        let meta = self.find_checkpoint(&id)?;
        let manifest_raw = std::fs::read(&meta.manifest_path).map_err(|error| {
            PlatformError::new("INTERNAL", format!("读取备份清单失败: {error}"))
        })?;
        let manifest: Value = serde_json::from_slice(&manifest_raw).map_err(|error| {
            PlatformError::new("INTERNAL", format!("解析备份清单失败: {error}"))
        })?;
        let db_bytes = std::fs::read(&meta.db_path).map_err(|error| {
            PlatformError::new("INTERNAL", format!("读取备份数据库失败: {error}"))
        })?;
        let database_base64 = BASE64_STANDARD.encode(db_bytes);
        self.audit("backup.export", &meta.id)?;
        Ok(json!({
            "fileName": format!("digilegacy-{}.backup.json", meta.id),
            "manifest": manifest,
            "databaseBase64": database_base64,
            "size": meta.size,
            "sha256": manifest.get("db_sha256").and_then(Value::as_str).unwrap_or(""),
        }))
    }

    /// Produce the sanitized diagnostics document used by the audit SLO.
    /// Structural metadata only; no row values or credentials are included.
    pub fn diagnostics_export(&self) -> Result<Value, PlatformError> {
        let text = self
            .store
            .diagnostics_json()
            .map_err(|error| PlatformError::new("INTERNAL", format!("诊断导出失败: {error}")))?;
        let data: Value = serde_json::from_str(&text)
            .map_err(|error| PlatformError::new("INTERNAL", format!("诊断解析失败: {error}")))?;
        self.audit("diagnostics.export", "snapshot")?;
        Ok(data)
    }

    fn vault_config(
        &self,
    ) -> Result<Option<digilegacy_security::session::VaultConfig>, PlatformError> {
        self.store
            .read(|conn| {
                let exists: i64 = conn.query_row(
                    "SELECT count(*) FROM security_config WHERE id=1",
                    [],
                    |r| r.get(0),
                )?;
                if exists == 0 {
                    return Ok(None);
                }
                let (kdf_salt, verifier, wrapped_dek): (String, String, String) = conn.query_row(
                    "SELECT kdf_salt, verifier, coalesce(wrapped_dek,'') FROM security_config WHERE id=1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )?;
                Ok(Some(digilegacy_security::session::VaultConfig {
                    kdf_salt,
                    verifier,
                    wrapped_dek,
                }))
            })
            .map_err(|e| PlatformError::new("INTERNAL", e.to_string()))
    }

    fn vault_configured(&self) -> Result<bool, PlatformError> {
        Ok(self.vault_config()?.is_some())
    }

    fn unlock_guard(&self) -> Result<std::sync::MutexGuard<'_, UnlockGuard>, PlatformError> {
        self.unlock_guard
            .lock()
            .map_err(|_| PlatformError::new("INTERNAL", "解锁限速器不可用"))
    }

    /// Bootstrap the vault from the local CLI. This is deliberately absent from
    /// the HTTP/Agent surfaces: only the machine owner can set the first password.
    pub fn security_init(&self, password: &str) -> Result<Value, PlatformError> {
        if password.chars().count() < 8 {
            return Err(PlatformError::new(
                "INVALID_ARGS",
                "主密码至少需要 8 个字符",
            ));
        }
        if self.vault_configured()? {
            return Err(PlatformError::new("CONFLICT", "保险库已初始化"));
        }
        let vault = digilegacy_security::session::create_vault(password)
            .map_err(|e| PlatformError::new("INTERNAL", e))?;
        digilegacy_security::session::unlock(password, &vault.config)
            .map_err(|e| PlatformError::new("INTERNAL", e))?;
        let old_key = self.config_key()?;
        let dek = digilegacy_security::vault::get_key()
            .ok_or_else(|| PlatformError::new("INTERNAL", "保险库未解锁"))?;
        let new_key = derive_domain_key(&dek, CONNECTION_CONFIG_DOMAIN)
            .map_err(|e| PlatformError::new("INTERNAL", e))?;
        let migrated = self.store.write(|conn| {
            let tx = conn.transaction()?;
            migrate_encrypted_rows(&tx, old_key.as_deref(), &new_key)?;
            tx.execute(
                "INSERT INTO security_config (id, kdf_salt, verifier, recovery_seal, created_at, wrapped_dek)
                 VALUES (1,?1,?2,?3,?4,?5)",
                rusqlite::params![
                    vault.config.kdf_salt,
                    vault.config.verifier,
                    vault.recovery_seal,
                    chrono::Utc::now().to_rfc3339(),
                    vault.config.wrapped_dek,
                ],
            )?;
            tx.commit()?;
            Ok(())
        });
        if let Err(error) = migrated {
            digilegacy_security::session::lock();
            return Err(PlatformError::new("INTERNAL", error.to_string()));
        }
        self.audit("security.init", "vault")?;
        Ok(json!({
            "configured": true,
            "locked": false,
            "recoveryCode": vault.recovery_code,
            "recoveryConfigured": true,
            "keySource": "passphrase",
            "lastBackupAt": "",
        }))
    }

    /// HTTP/Web counterpart of the local `security init` bootstrap. Only
    /// reachable through the authenticated write surface while no vault exists;
    /// once initialized, subsequent calls fail with CONFLICT.
    pub fn security_init_command(&self, args: Value) -> Result<Value, PlatformError> {
        let password = args
            .get("password")
            .and_then(Value::as_str)
            .ok_or_else(|| PlatformError::new("INVALID_ARGS", "缺少主密码"))?;
        self.security_init(password)
    }

    pub fn security_unlock(&self, args: Value) -> Result<Value, PlatformError> {
        let password = args
            .get("password")
            .and_then(Value::as_str)
            .ok_or_else(|| PlatformError::new("INVALID_ARGS", "缺少主密码"))?;
        let config = self.vault_config()?.ok_or_else(|| {
            PlatformError::new(
                "CONFLICT",
                "保险库尚未初始化；请先在控制台或本地 CLI 初始化保险库",
            )
        })?;
        let mut guard = self.unlock_guard()?;
        guard.check()?;
        if let Err(error) = digilegacy_security::session::unlock(password, &config) {
            let blocked = guard.fail();
            drop(guard);
            if blocked {
                return Err(PlatformError::new(
                    "RATE_LIMITED",
                    "尝试次数过多，请稍后再试",
                ));
            }
            return Err(PlatformError::new("INVALID_ARGS", error));
        }
        guard.reset();
        drop(guard);
        self.audit("security.unlock", "vault")?;
        self.security_status()
    }

    pub fn security_recover(&self, args: Value) -> Result<Value, PlatformError> {
        let code = args
            .get("code")
            .and_then(Value::as_str)
            .ok_or_else(|| PlatformError::new("INVALID_ARGS", "缺少恢复码"))?;
        let config = self.vault_config()?.ok_or_else(|| {
            PlatformError::new(
                "CONFLICT",
                "保险库尚未初始化；请先在控制台或本地 CLI 初始化保险库",
            )
        })?;
        let seal: String = self
            .store
            .read(|conn| {
                conn.query_row(
                    "SELECT coalesce(recovery_seal,'') FROM security_config WHERE id=1",
                    [],
                    |row| row.get(0),
                )
            })
            .map_err(|error| PlatformError::new("INTERNAL", error.to_string()))?;
        if seal.trim().is_empty() {
            return Err(PlatformError::new("CONFLICT", "保险库未配置恢复码"));
        }
        let mut guard = self.unlock_guard()?;
        guard.check()?;
        if let Err(error) = digilegacy_security::session::unlock_with_recovery(code, &seal, &config)
        {
            let blocked = guard.fail();
            drop(guard);
            if blocked {
                return Err(PlatformError::new(
                    "RATE_LIMITED",
                    "尝试次数过多，请稍后再试",
                ));
            }
            return Err(PlatformError::new("INVALID_ARGS", error));
        }
        guard.reset();
        drop(guard);
        self.audit("security.recover", "vault")?;
        self.security_status()
    }

    /// SEC-03：把当前保险库的数据密钥拆成可打印的 Shamir 恢复份额。
    /// 份额只在本次响应里出现一次（不落库）；落库的只有恢复元数据
    /// （门限、批次指纹、KDF 盐），供 `security.shares.recover` 校验与解包。
    pub fn security_shares_create(&self, args: Value) -> Result<Value, PlatformError> {
        #[derive(serde::Deserialize)]
        struct Input {
            threshold: u8,
            total: u8,
            #[serde(default)]
            passphrase: Option<String>,
        }
        let input: Input = parse(args)?;
        let key = digilegacy_security::vault::get_key()
            .ok_or_else(|| PlatformError::new("VAULT_LOCKED", "保险库已锁定；请先解锁"))?;
        let kit = digilegacy_security::shares::generate_shares(
            &key,
            input.threshold,
            input.total,
            input.passphrase.as_deref(),
        )
        .map_err(|e| PlatformError::new("INVALID_ARGS", e))?;
        let html = digilegacy_security::shares::render_kit_html(&kit.meta, &kit.codes);
        let stored = json!({ "meta": kit.meta, "kdfSalt": kit.kdf_salt }).to_string();
        self.store
            .write(|conn| {
                conn.execute(
                    "INSERT INTO app_settings (key,value,updated_at) VALUES (?1,?2,?3)
                     ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
                    rusqlite::params![
                        "security.shares",
                        stored,
                        chrono::Utc::now().to_rfc3339()
                    ],
                )?;
                Ok(())
            })
            .map_err(|e| PlatformError::new("INTERNAL", e.to_string()))?;
        self.audit("security.shares.create", "vault")?;
        Ok(json!({
            "threshold": kit.meta.threshold,
            "total": kit.meta.total,
            "fingerprint": kit.meta.fingerprint,
            "createdAt": kit.meta.created_at,
            "passphraseProtected": kit.meta.passphrase_protected,
            "codes": kit.codes,
            "html": html,
        }))
    }

    /// SEC-03：用集齐的恢复份额（+ 可选恢复口令）重建数据密钥并解锁会话。
    /// 与恢复码共用同一把解锁限速器；重建出的密钥必须通过保险库校验器，
    /// 否则按失败计数并拒绝进入（绝不清空现有数据）。
    pub fn security_shares_recover(&self, args: Value) -> Result<Value, PlatformError> {
        #[derive(serde::Deserialize)]
        struct Input {
            codes: Vec<String>,
            #[serde(default)]
            passphrase: Option<String>,
        }
        let input: Input = parse(args)?;
        let config = self.vault_config()?.ok_or_else(|| {
            PlatformError::new(
                "CONFLICT",
                "保险库尚未初始化；请先在控制台或本地 CLI 初始化保险库",
            )
        })?;
        let stored: Option<String> = self
            .store
            .read(|conn| {
                Ok(conn
                    .query_row(
                        "SELECT value FROM app_settings WHERE key='security.shares'",
                        [],
                        |row| row.get::<_, String>(0),
                    )
                    .ok())
            })
            .map_err(|e| PlatformError::new("INTERNAL", e.to_string()))?;
        let stored = stored.ok_or_else(|| {
            PlatformError::new("CONFLICT", "尚未生成恢复份额；请先在安全设置中生成恢复包")
        })?;
        let parsed: Value = serde_json::from_str(&stored)
            .map_err(|e| PlatformError::new("INTERNAL", format!("恢复份额元数据损坏: {e}")))?;
        let meta: digilegacy_security::shares::KitMeta =
            serde_json::from_value(parsed.get("meta").cloned().unwrap_or(Value::Null))
                .map_err(|e| PlatformError::new("INTERNAL", format!("恢复份额元数据损坏: {e}")))?;
        let kdf_salt = parsed.get("kdfSalt").and_then(Value::as_str);
        let mut guard = self.unlock_guard()?;
        guard.check()?;
        let key = match digilegacy_security::shares::recover_from_shares(
            &input.codes,
            &meta,
            input.passphrase.as_deref(),
            kdf_salt,
        ) {
            Ok(key) => key,
            Err(error) => {
                let blocked = guard.fail();
                drop(guard);
                if blocked {
                    return Err(PlatformError::new(
                        "RATE_LIMITED",
                        "尝试次数过多，请稍后再试",
                    ));
                }
                return Err(PlatformError::new("INVALID_ARGS", error));
            }
        };
        if !digilegacy_security::vault::verify_key(&config.verifier, &key) {
            let blocked = guard.fail();
            drop(guard);
            if blocked {
                return Err(PlatformError::new(
                    "RATE_LIMITED",
                    "尝试次数过多，请稍后再试",
                ));
            }
            return Err(PlatformError::new(
                "INVALID_ARGS",
                "这些份额不属于当前保险库（主密钥不匹配）",
            ));
        }
        digilegacy_security::vault::set_key(key);
        guard.reset();
        drop(guard);
        self.audit("security.shares.recover", "vault")?;
        self.security_status()
    }

    pub fn security_lock(&self) -> Result<Value, PlatformError> {
        digilegacy_security::session::lock();
        self.audit("security.lock", "vault")?;
        self.security_status()
    }

    pub fn security_status(&self) -> Result<Value, PlatformError> {
        let details = self
            .store
            .read(|conn| {
                let configured: i64 =
                    conn.query_row("SELECT count(*) FROM security_config WHERE id=1", [], |r| {
                        r.get(0)
                    })?;
                let recovery: i64 = conn
                    .query_row(
                        "SELECT CASE WHEN length(coalesce(recovery_seal,'')) > 0 THEN 1 ELSE 0 END
                         FROM security_config WHERE id=1",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                let last_backup: String = conn
                    .query_row(
                        "SELECT coalesce(max(at),'') FROM audit_log WHERE kind LIKE 'backup%'",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap_or_default();
                Ok((configured, recovery, last_backup))
            })
            .map_err(|e| PlatformError::new("INTERNAL", e.to_string()))?;
        let configured = details.0 > 0;
        let locked = configured
            && matches!(
                digilegacy_security::session::state(),
                digilegacy_security::VaultState::Locked
            );
        Ok(json!({
            "configured": configured,
            "locked": locked,
            "recoveryConfigured": details.1 != 0,
            "keySource": if configured { "passphrase" } else { "unknown" },
            "lastBackupAt": details.2,
        }))
    }

    pub(crate) fn audit(&self, kind: &str, subject: &str) -> Result<(), PlatformError> {
        self.store
            .append_audit(kind, subject, "ok", "")
            .map(|_| ())
            .map_err(|e| PlatformError::new("INTERNAL", format!("审计写入失败: {e}")))
    }
}

fn anchor_write_error(error: digilegacy_store::StoreError) -> PlatformError {
    PlatformError::new("INTERNAL", format!("写入审计锚点失败: {error}"))
}

fn checkpoint_summary(meta: &checkpoint::CheckpointMeta) -> Value {
    json!({
        "id": meta.id,
        "label": meta.label,
        "createdAt": meta.created_at,
        "schemaVersion": meta.schema_version,
        "size": meta.size,
        "auto": meta.auto,
    })
}

fn checkpoint_summary_value(meta: &Value) -> Value {
    json!({
        "id": meta.get("id").and_then(Value::as_str).unwrap_or(""),
        "label": meta.get("label").and_then(Value::as_str).unwrap_or(""),
        "createdAt": meta.get("created_at").and_then(Value::as_str).unwrap_or(""),
        "schemaVersion": meta.get("schema_version").and_then(Value::as_i64).unwrap_or(0),
        "size": meta.get("size").and_then(Value::as_u64).unwrap_or(0),
        "auto": meta.get("auto").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn checkpoint_id(args: &Value) -> Result<String, PlatformError> {
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if id.is_empty() {
        return Err(PlatformError::invalid_args("检查点 id 不能为空"));
    }
    Ok(id.to_string())
}

fn migrate_encrypted_rows(
    tx: &rusqlite::Transaction<'_>,
    old_key: Option<&[u8; 32]>,
    new_key: &[u8; 32],
) -> Result<(), digilegacy_store::StoreError> {
    let encrypted_connections: Vec<(i64, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, config_enc FROM connections WHERE config_enc LIKE 'enc:%'")
            .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?
    };
    for (id, payload) in encrypted_connections {
        let old = old_key.ok_or_else(|| {
            digilegacy_store::StoreError::State("连接配置已加密但旧密钥不可用".to_string())
        })?;
        let plain = digilegacy_security::decrypt_field_any(&payload, old)
            .map_err(digilegacy_store::StoreError::State)?;
        let encrypted = digilegacy_security::encrypt_field_v2(&plain, new_key)
            .map_err(digilegacy_store::StoreError::State)?;
        tx.execute(
            "UPDATE connections SET config_enc=?1 WHERE id=?2",
            rusqlite::params![encrypted, id],
        )
        .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?;
    }
    let encrypted_candidates: Vec<(i64, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, payload_enc FROM policy_candidates WHERE payload_enc LIKE 'enc:%'")
            .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?
    };
    for (id, payload) in encrypted_candidates {
        let old = old_key.ok_or_else(|| {
            digilegacy_store::StoreError::State("政策候选已加密但旧密钥不可用".to_string())
        })?;
        let plain = digilegacy_security::decrypt_field_any(&payload, old)
            .map_err(digilegacy_store::StoreError::State)?;
        let encrypted = digilegacy_security::encrypt_field_v2(&plain, new_key)
            .map_err(digilegacy_store::StoreError::State)?;
        tx.execute(
            "UPDATE policy_candidates SET payload_enc=?1 WHERE id=?2",
            rusqlite::params![encrypted, id],
        )
        .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?;
    }
    let encrypted_attachments: Vec<(i64, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, content_enc FROM asset_attachments WHERE content_enc LIKE 'enc:%'")
            .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?
    };
    for (id, payload) in encrypted_attachments {
        let old = old_key.ok_or_else(|| {
            digilegacy_store::StoreError::State("凭证附件已加密但旧密钥不可用".to_string())
        })?;
        let plain = digilegacy_security::decrypt_field_any(&payload, old)
            .map_err(digilegacy_store::StoreError::State)?;
        let encrypted = digilegacy_security::encrypt_field_v2(&plain, new_key)
            .map_err(digilegacy_store::StoreError::State)?;
        tx.execute(
            "UPDATE asset_attachments SET content_enc=?1 WHERE id=?2",
            rusqlite::params![encrypted, id],
        )
        .map_err(|e| digilegacy_store::StoreError::State(e.to_string()))?;
    }
    Ok(())
}

fn parse<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, PlatformError> {
    serde_json::from_value(args).map_err(|e| PlatformError::invalid_args(e.to_string()))
}

fn map_domain(error: DomainError) -> PlatformError {
    match error {
        DomainError::NotFound(message) => PlatformError::new("NOT_FOUND", message),
        DomainError::Invalid(message) => PlatformError::new("INVALID_ARGS", message),
        DomainError::Conflict(message) => PlatformError::new("CONFLICT", message),
        DomainError::Store(digilegacy_store::StoreError::State(message)) => {
            PlatformError::new("STORE_NOT_READY", message)
        }
        DomainError::Store(other) => PlatformError::new("INTERNAL", other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> Application {
        Application::new(Arc::new(Store::open_in_memory(None).unwrap()))
    }

    #[test]
    fn skills_registry_and_harness_status_are_consistent() {
        let app = app();
        let saved = app
            .dispatch(
                "skills.upsert",
                json!({
                    "name": "Research",
                    "description": "Cite sources",
                    "instructions": "Prefer primary sources."
                }),
            )
            .unwrap();
        assert_eq!(saved["name"], "Research");
        assert_eq!(saved["enabled"], true);
        let list = app.dispatch("skills.list", json!({})).unwrap();
        assert_eq!(list["total"], 9, "8 built-in skills plus the user skill");
        let status = app.dispatch("agent.harness.status", json!({})).unwrap();
        assert_eq!(status["skills"]["total"], 9);
        assert_eq!(
            status["skills"]["enabled"], 4,
            "3 core built-ins plus the user skill"
        );
        assert_eq!(status["skills"]["builtin"], 8);
        assert_eq!(status["builtinMcp"].as_array().unwrap().len(), 6);
        assert_eq!(status["tools"]["total"], 23);
        let deleted = app
            .dispatch("skills.delete", json!({ "id": saved["id"] }))
            .unwrap();
        assert_eq!(deleted["name"], "Research");
        assert_eq!(app.dispatch("skills.list", json!({})).unwrap()["total"], 8);
    }

    #[test]
    fn drill_commands_record_history_audit_and_overview_counts() {
        let app = app();
        let checks: Vec<Value> = [
            "found_package",
            "understood_steps",
            "materials_ready",
            "reach_heir",
            "support_path",
            "independent",
        ]
        .iter()
        .map(|id| json!({ "id": id, "ok": true, "note": "" }))
        .collect();
        let run = app
            .dispatch(
                "drills.record",
                json!({
                    "checks": checks,
                    "blockers": "",
                    "suggestions": "补齐每个平台的办理入口",
                    "durationSeconds": 90
                }),
            )
            .unwrap();
        assert_eq!(run["result"], "passed");
        assert_eq!(run["blockerCount"], 0);
        assert_eq!(run["checkCount"], 6);
        assert_eq!(run["durationSeconds"], 90);
        assert_eq!(run["planComplete"], false);

        let list = app.dispatch("drills.list", json!({})).unwrap();
        assert_eq!(list["total"], 1);
        assert_eq!(list["items"][0]["id"], run["id"]);
        assert_eq!(list["items"][0]["suggestions"], "补齐每个平台的办理入口");

        let overview = app.dispatch("app.overview", json!({})).unwrap();
        assert_eq!(overview["drillsTotal"], 1);
        assert_eq!(overview["drillsPassed"], 1);
        assert_eq!(overview["lastDrillAt"], run["finishedAt"]);

        let audit = app
            .dispatch("audit.list", json!({ "kind": "drill.record" }))
            .unwrap();
        assert!(audit["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "drill.record"));

        let invalid = app
            .dispatch("drills.record", json!({ "checks": [] }))
            .unwrap_err();
        assert_eq!(invalid.code, "INVALID_ARGS");
        assert_eq!(app.dispatch("drills.list", json!({})).unwrap()["total"], 1);
    }

    #[test]
    fn unlock_guard_blocks_after_five_failures() {
        let mut guard = UnlockGuard::default();
        for _ in 0..4 {
            assert!(!guard.fail());
        }
        assert!(guard.fail());
        assert_eq!(guard.check().unwrap_err().code, "RATE_LIMITED");
        guard.reset();
        assert!(guard.check().is_ok());
    }

    #[test]
    fn security_recovery_unlocks_with_one_time_code() {
        let _guard = digilegacy_security::test_lock();
        let app = Application::new(Arc::new(Store::open_in_memory(None).unwrap()));
        let init = app.security_init("correct horse battery").unwrap();
        let code = init["recoveryCode"].as_str().unwrap().to_string();
        digilegacy_security::session::lock();
        let status = app.security_recover(json!({ "code": code })).unwrap();
        assert_eq!(status["configured"], true);
        assert_eq!(status["locked"], false);
        digilegacy_security::session::lock();
    }

    #[test]
    fn security_shares_create_and_recover_unlock_the_vault() {
        let _guard = digilegacy_security::test_lock();
        let app = Application::new(Arc::new(Store::open_in_memory(None).unwrap()));
        app.security_init("correct horse battery").unwrap();
        let created = app
            .dispatch(
                "security.shares.create",
                json!({ "threshold": 3, "total": 5 }),
            )
            .unwrap();
        let codes: Vec<String> = created["codes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect();
        assert_eq!(codes.len(), 5);
        assert_eq!(created["threshold"], 3);
        assert_eq!(created["passphraseProtected"], false);
        assert!(created["html"].as_str().unwrap().contains("恢复步骤"));

        // 份额只在响应里出现一次，不落库；落库的只有元数据（门限/指纹/盐）
        let stored: String = app
            .store
            .read(|conn| {
                conn.query_row(
                    "SELECT value FROM app_settings WHERE key='security.shares'",
                    [],
                    |row| row.get(0),
                )
            })
            .unwrap();
        assert!(stored.contains("fingerprint"));
        assert!(!stored.contains(&codes[0]));

        digilegacy_security::session::lock();
        assert_eq!(app.security_status().unwrap()["locked"], true);
        // 锁定态下普通命令被挡住，但份额恢复仍可达
        assert_eq!(
            app.dispatch("assets.list", json!({})).unwrap_err().code,
            "VAULT_LOCKED"
        );
        // 份额不足 → 明确报错，不进入
        let short = app
            .dispatch("security.shares.recover", json!({ "codes": codes[0..2] }))
            .unwrap_err();
        assert_eq!(short.code, "INVALID_ARGS");
        assert_eq!(app.security_status().unwrap()["locked"], true);
        let status = app
            .dispatch("security.shares.recover", json!({ "codes": codes[0..3] }))
            .unwrap();
        assert_eq!(status["locked"], false);
        assert_eq!(status["configured"], true);
        digilegacy_security::session::lock();
    }

    #[test]
    fn security_shares_passphrase_protection_is_enforced() {
        let _guard = digilegacy_security::test_lock();
        let app = Application::new(Arc::new(Store::open_in_memory(None).unwrap()));
        app.security_init("correct horse battery").unwrap();
        let created = app
            .dispatch(
                "security.shares.create",
                json!({ "threshold": 2, "total": 3, "passphrase": "correct horse battery" }),
            )
            .unwrap();
        assert_eq!(created["passphraseProtected"], true);
        let codes: Vec<String> = created["codes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect();
        digilegacy_security::session::lock();
        let missing = app
            .dispatch("security.shares.recover", json!({ "codes": codes[0..2] }))
            .unwrap_err();
        assert_eq!(missing.code, "INVALID_ARGS");
        let wrong = app
            .dispatch(
                "security.shares.recover",
                json!({ "codes": codes[0..2], "passphrase": "wrong passphrase" }),
            )
            .unwrap_err();
        assert_eq!(wrong.code, "INVALID_ARGS");
        let status = app
            .dispatch(
                "security.shares.recover",
                json!({ "codes": codes[0..2], "passphrase": "correct horse battery" }),
            )
            .unwrap();
        assert_eq!(status["locked"], false);
        digilegacy_security::session::lock();
    }

    #[test]
    fn security_shares_recover_requires_a_generated_kit() {
        let _guard = digilegacy_security::test_lock();
        let app = Application::new(Arc::new(Store::open_in_memory(None).unwrap()));
        app.security_init("correct horse battery").unwrap();
        digilegacy_security::session::lock();
        let missing = app
            .dispatch(
                "security.shares.recover",
                json!({ "codes": ["DGL1-AAAA-AAAA-AAAA", "DGL1-BBBB-BBBB-BBBB"] }),
            )
            .unwrap_err();
        assert_eq!(missing.code, "CONFLICT");
        // 未解锁时不能生成份额
        let locked = app
            .dispatch(
                "security.shares.create",
                json!({ "threshold": 2, "total": 3 }),
            )
            .unwrap_err();
        assert_eq!(locked.code, "VAULT_LOCKED");
        digilegacy_security::session::lock();
    }

    #[test]
    fn security_init_command_is_one_time_and_returns_recovery_code() {
        let _guard = digilegacy_security::test_lock();
        let app = Application::new(Arc::new(Store::open_in_memory(None).unwrap()));
        let short = app
            .dispatch("security.init", json!({ "password": "short" }))
            .unwrap_err();
        assert_eq!(short.code, "INVALID_ARGS");
        let init = app
            .dispatch(
                "security.init",
                json!({ "password": "correct horse battery" }),
            )
            .unwrap();
        assert_eq!(init["configured"], true);
        assert_eq!(init["locked"], false);
        assert!(init["recoveryCode"].as_str().unwrap_or_default().len() >= 16);
        let again = app
            .dispatch("security.init", json!({ "password": "another password" }))
            .unwrap_err();
        assert_eq!(again.code, "CONFLICT");
        let status = app.dispatch("security.status", json!({})).unwrap();
        assert_eq!(status["configured"], true);
        digilegacy_security::session::lock();
    }

    #[test]
    fn security_init_rekeys_existing_connection_secrets() {
        let _guard = digilegacy_security::test_lock();
        let app =
            Application::with_config_key(Arc::new(Store::open_in_memory(None).unwrap()), [3u8; 32]);
        let saved = app
            .connections_upsert(json!({
                "kind": "webhook",
                "label": "family",
                "endpoint": "http://127.0.0.1:8791/hook",
                "token": "top-secret-token",
                "enabled": true
            }))
            .unwrap();
        let id = saved["id"].as_str().unwrap().to_string();
        let init = app.security_init("correct horse battery").unwrap();
        assert_eq!(init["configured"], true);
        assert!(!init["recoveryCode"].as_str().unwrap_or_default().is_empty());

        let encrypted = digilegacy_domains::connections::config_enc(app.store(), &id).unwrap();
        let new_key = app.config_key().unwrap().unwrap();
        let plain = digilegacy_security::decrypt_field_any(&encrypted, &new_key).unwrap();
        assert!(plain.contains("top-secret-token"));
        assert!(digilegacy_security::decrypt_field_any(&encrypted, &[3u8; 32]).is_err());

        app.dispatch("security.lock", json!({})).unwrap();
        assert!(app.dispatch("assets.list", json!({})).is_err());
    }

    #[test]
    fn checkpoint_commands_create_list_and_verify() {
        let dir = std::env::temp_dir().join(format!(
            "dgl_ckpt_app_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let key = [7u8; 32];
        let store = Store::open(dir.join("live.db"), Some(&key)).unwrap();
        let app = Application {
            store: Arc::new(store),
            config_key: None,
            db_key: Some(Zeroizing::new(key)),
            unlock_guard: Arc::new(Mutex::new(UnlockGuard::default())),
        };

        let meta = app.security_checkpoint("before-upgrade").unwrap();
        let id = meta["id"].as_str().unwrap().to_string();
        assert_eq!(meta["schema_version"], 22);
        assert_eq!(
            app.security_checkpoints()
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let verified = app.security_verify_checkpoint(&id).unwrap();
        assert_eq!(verified["verified"], true);
        assert!(app.security_verify_checkpoint("missing").is_err());
        let status = app.security_status().unwrap();
        assert!(!status["lastBackupAt"].as_str().unwrap().is_empty());

        drop(app);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn read_commands_are_live() {
        let app = app();
        let data = app.dispatch("app.overview", json!({})).unwrap();
        assert_eq!(data["assetsTotal"], 0);
        let data = app.dispatch("plan.get", json!({})).unwrap();
        assert_eq!(data["trigger"]["days"], 30);
        let data = app.dispatch("assets.list", json!({})).unwrap();
        assert_eq!(data["total"], 0);
        let data = app.dispatch("notifications.list", json!({})).unwrap();
        assert_eq!(data["total"], 0);
        assert!(data["items"].as_array().unwrap().is_empty());
        let data = app.dispatch("connections.list", json!({})).unwrap();
        assert_eq!(data["total"], 0);
        assert!(data["items"].as_array().unwrap().is_empty());
    }

    #[test]
    fn notification_payloads_match_channel_envelopes() {
        let item = notify::Notification {
            id: "7".to_string(),
            created_at: "2026-11-19T10:00:00+08:00".to_string(),
            trigger_event_id: 3,
            kind: "final".to_string(),
            recipient: "heir@example.com".to_string(),
            recipient_role: "heir".to_string(),
            subject: "遗产交接".to_string(),
            body: "请查收".to_string(),
            status: "pending".to_string(),
            attempts: 0,
            last_error: String::new(),
            sent_at: String::new(),
        };
        let generic = notification_payload("webhook", &item);
        assert_eq!(generic["event"], "digilegacy.trigger.final");
        let feishu = notification_payload("feishu", &item);
        assert_eq!(feishu["msg_type"], "text");
        assert!(feishu["content"]["text"]
            .as_str()
            .unwrap()
            .contains("遗产交接"));
        let wecom = notification_payload("wecom", &item);
        assert_eq!(wecom["msgtype"], "text");
        assert!(wecom["text"]["content"]
            .as_str()
            .unwrap()
            .contains("遗产交接"));
    }

    #[test]
    fn discovery_and_bulk_create_are_idempotent() {
        let app = app();
        let result = app
            .dispatch("assets.discover", json!({ "category": "finance" }))
            .unwrap();
        assert_eq!(result["total"], 6);
        let bulk = app
            .dispatch(
                "assets.bulkCreate",
                json!({ "items": [
                    { "name": "微信零钱", "kind": "account", "platform": "微信" },
                    { "name": "支付宝余额", "kind": "account", "platform": "支付宝" }
                ] }),
            )
            .unwrap();
        assert_eq!(bulk["created"], 2);
        let rerun = app
            .dispatch(
                "assets.bulkCreate",
                json!({ "items": [
                    { "name": "微信零钱", "kind": "account", "platform": "微信" }
                ] }),
            )
            .unwrap();
        assert_eq!(rerun["created"], 0);
        assert_eq!(rerun["skipped"], 1);
    }

    #[test]
    fn create_update_get_roundtrip_and_audit() {
        let app = app();
        let created = app
            .dispatch(
                "assets.create",
                json!({
                    "name": "主邮箱", "kind": "account",
                    "platform": "示例邮箱", "value": "120", "note": "家人"
                }),
            )
            .unwrap();
        assert_eq!(created["name"], "主邮箱");
        let id = created["id"].as_str().unwrap().to_string();

        let page = app
            .dispatch("assets.list", json!({ "status": "all", "q": "邮箱" }))
            .unwrap();
        assert_eq!(page["total"], 1);

        let updated = app
            .dispatch(
                "assets.update",
                json!({
                    "id": id, "name": "主邮箱2", "kind": "account",
                    "platform": "示例邮箱", "value": "150", "note": "新备注"
                }),
            )
            .unwrap();
        assert_eq!(updated["value"], "150");

        let fetched = app.dispatch("assets.get", json!({ "id": id })).unwrap();
        assert_eq!(fetched["name"], "主邮箱2");

        let overview = app.dispatch("app.overview", json!({})).unwrap();
        assert_eq!(overview["assetsTotal"], 1);
        assert!(overview["activity"].as_array().unwrap().len() >= 2);
    }

    #[test]
    fn deep_asset_fields_kind_filter_and_hard_delete() {
        let app = app();
        let created = app
            .dispatch(
                "assets.create",
                json!({
                    "name": "鼓浪屿老宅", "kind": "real_estate",
                    "platform": "不动产登记中心",
                    "valueStatus": "unknown", "note": "待评估",
                    "identifier": "闽(2026)第0001号", "ownershipShare": "50%",
                    "beneficiary": "林小雨", "beneficiaryContact": "lin@example.com",
                    "credentialLocation": "保险柜 A-03", "expiresAt": "2056-12-31",
                    "quantity": "1", "unit": "套"
                }),
            )
            .unwrap();
        let id = created["id"].as_str().unwrap().to_string();
        assert_eq!(created["identifier"], "闽(2026)第0001号");
        assert_eq!(created["ownershipShare"], "50%");
        assert_eq!(created["beneficiary"], "林小雨");
        assert_eq!(created["credentialLocation"], "保险柜 A-03");

        let real_estate = app
            .dispatch(
                "assets.list",
                json!({ "status": "all", "kind": "real_estate" }),
            )
            .unwrap();
        assert_eq!(real_estate["total"], 1);
        let vehicles = app
            .dispatch("assets.list", json!({ "status": "all", "kind": "vehicle" }))
            .unwrap();
        assert_eq!(vehicles["total"], 0);

        let active_delete = app.dispatch("assets.delete", json!({ "id": id, "confirm": true }));
        assert!(active_delete.is_err());

        app.dispatch(
            "assets.update",
            json!({
                "id": id, "name": "鼓浪屿老宅", "kind": "real_estate",
                "platform": "不动产登记中心", "status": "archived"
            }),
        )
        .unwrap();
        let fetched = app.dispatch("assets.get", json!({ "id": id })).unwrap();
        assert_eq!(fetched["status"], "archived");
        assert_eq!(fetched["beneficiary"], "林小雨");
        assert_eq!(fetched["credentialLocation"], "保险柜 A-03");

        let no_confirm = app.dispatch("assets.delete", json!({ "id": id }));
        assert!(no_confirm.is_err());
        let deleted = app
            .dispatch("assets.delete", json!({ "id": id, "confirm": true }))
            .unwrap();
        assert_eq!(deleted["deleted"], true);
        assert!(app.dispatch("assets.get", json!({ "id": id })).is_err());
    }

    #[test]
    fn policy_list_and_get_are_live() {
        let app = app();
        policy::seed_if_empty(app.store()).unwrap();
        let page = app
            .dispatch("policies.list", json!({ "q": "支付宝" }))
            .unwrap();
        assert!(page["total"].as_i64().unwrap() >= 1);
        let id = page["items"][0]["id"].as_str().unwrap().to_string();
        let one = app.dispatch("policies.get", json!({ "id": id })).unwrap();
        assert!(!one["name"].as_str().unwrap().is_empty());
        assert_eq!(one["provenance"]["status"], "unverified");

        let updated = app
            .dispatch(
                "policies.provenance.set",
                json!({ "id": id, "status": "verified", "sourceUrl": "https://example.com", "note": "测试核对" }),
            )
            .unwrap();
        assert_eq!(updated["provenance"]["status"], "verified");
        assert!(!updated["provenance"]["verifiedAt"]
            .as_str()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn runtime_pauses_for_write_and_resumes_after_approval() {
        let app = app();
        let created = app
            .dispatch(
                "assets.create",
                json!({
                    "name": "主邮箱", "kind": "account",
                    "platform": "示例邮箱", "value": "120", "note": "家人"
                }),
            )
            .unwrap();
        let asset_id = created["id"].as_str().unwrap().to_string();

        let run = app
            .dispatch(
                "agent.runs.start",
                json!({
                    "task": "更新资产估值",
                    "steps": [
                        { "tool": "overview.get", "args": {} },
                        { "tool": "assets.update", "args": {
                            "id": asset_id, "name": "主邮箱", "kind": "account",
                            "platform": "示例邮箱", "value": "180", "note": "家人"
                        }}
                    ]
                }),
            )
            .unwrap();
        assert_eq!(run["status"], "waiting_approval");
        let run_id = run["id"].as_str().unwrap().to_string();
        let approvals = app
            .dispatch("agent.approvals.list", json!({ "status": "pending" }))
            .unwrap();
        assert_eq!(approvals["pending"], 1);
        let approval_id = approvals["items"][0]["id"].as_str().unwrap().to_string();

        let decided = app
            .dispatch(
                "agent.approvals.decide",
                json!({ "id": approval_id, "decision": "approve", "reason": "核对无误" }),
            )
            .unwrap();
        assert_eq!(decided["status"], "approved");

        let detail = app
            .dispatch("agent.runs.get", json!({ "id": run_id }))
            .unwrap();
        assert_eq!(detail["status"], "succeeded");
        assert_eq!(detail["steps"][1]["status"], "done");
        let asset = app
            .dispatch("assets.get", json!({ "id": asset_id }))
            .unwrap();
        assert_eq!(asset["value"], "180");
    }

    #[test]
    fn run_inherits_plan_usage() {
        let app = app();
        let usage = runs::Usage {
            tokens_in: 120,
            tokens_out: 45,
            cost_micros: 330,
            priced: true,
        };
        runs::record_plan(
            app.store(),
            "plan_test",
            "读取概览",
            "mock-model",
            &usage,
            "[]",
        )
        .unwrap();
        let mismatch = app
            .dispatch(
                "agent.runs.start",
                json!({
                    "task": "另一个任务",
                    "planId": "plan_test",
                    "steps": [{ "tool": "overview.get", "args": {} }]
                }),
            )
            .unwrap_err();
        assert_eq!(mismatch.code, "INVALID_ARGS");
        let run = app
            .dispatch(
                "agent.runs.start",
                json!({
                    "task": "读取概览",
                    "planId": "plan_test",
                    "steps": [{ "tool": "overview.get", "args": {} }]
                }),
            )
            .unwrap();
        assert_eq!(run["status"], "succeeded");
        assert_eq!(run["tokens"], 165);
        assert_eq!(run["tokensIn"], 120);
        assert_eq!(run["costMicros"], 330);
        assert_eq!(run["usagePriced"], true);
        assert_eq!(run["planId"], "plan_test");
        let list = app.dispatch("agent.runs.list", json!({})).unwrap();
        assert_eq!(list["items"][0]["tokens"], 165);
    }

    #[test]
    fn usage_summary_rolls_up_plans_without_double_counting_runs() {
        let app = app();
        let plan_id = "plan_usage_summary";
        let usage = runs::Usage {
            tokens_in: 100,
            tokens_out: 20,
            cost_micros: 140,
            priced: true,
        };
        runs::record_plan(app.store(), plan_id, "用量测试", "mock-model", &usage, "[]").unwrap();
        let run = app
            .dispatch(
                "agent.runs.start",
                json!({
                    "task": "用量测试",
                    "planId": plan_id,
                    "steps": [{ "tool": "overview.get", "args": {} }]
                }),
            )
            .unwrap();
        assert_eq!(run["tokens"], 120);
        let summary = app.dispatch("agent.usage.summary", json!({})).unwrap();
        assert_eq!(summary["totals"]["plans"], 1);
        assert_eq!(summary["totals"]["runs"], 1);
        assert_eq!(summary["totals"]["tokens"], 120);
        assert_eq!(summary["totals"]["costMicros"], 140);
        assert_eq!(summary["byModel"][0]["model"], "mock-model");
    }

    #[test]
    fn runtime_rejection_stops_run() {
        let app = app();
        let run = app
            .dispatch(
                "agent.runs.start",
                json!({
                    "task": "创建资产",
                    "steps": [{ "tool": "assets.create", "args": {
                        "name": "新资产", "kind": "other", "platform": "测试", "value": "1", "note": ""
                    }}]
                }),
            )
            .unwrap();
        assert_eq!(run["status"], "waiting_approval");
        let run_id = run["id"].as_str().unwrap().to_string();
        let approvals = app
            .dispatch("agent.approvals.list", json!({ "status": "pending" }))
            .unwrap();
        let approval_id = approvals["items"][0]["id"].as_str().unwrap().to_string();
        app.dispatch(
            "agent.approvals.decide",
            json!({ "id": approval_id, "decision": "reject", "reason": "不需要" }),
        )
        .unwrap();
        let detail = app
            .dispatch("agent.runs.get", json!({ "id": run_id }))
            .unwrap();
        assert_eq!(detail["status"], "rejected");
        assert_eq!(detail["steps"][0]["status"], "rejected");
    }

    #[test]
    fn runtime_budget_rejects_too_many_writes() {
        let app = app();
        let error = app
            .dispatch(
                "agent.runs.start",
                json!({
                    "task": "批量创建",
                    "maxWriteSteps": 1,
                    "steps": [
                        { "tool": "assets.create", "args": { "name": "A", "kind": "other" } },
                        { "tool": "assets.create", "args": { "name": "B", "kind": "other" } }
                    ]
                }),
            )
            .unwrap_err();
        assert_eq!(error.code, "INVALID_ARGS");
        assert!(error.message.contains("预算"));
    }

    #[test]
    fn runtime_cancel_expires_pending_approval() {
        let app = app();
        let run = app
            .dispatch(
                "agent.runs.start",
                json!({
                    "task": "取消写运行",
                    "steps": [{ "tool": "assets.create", "args": {
                        "name": "待取消", "kind": "other", "platform": "", "value": "", "note": ""
                    }}]
                }),
            )
            .unwrap();
        let run_id = run["id"].as_str().unwrap().to_string();
        let cancelled = app
            .dispatch("agent.runs.cancel", json!({ "id": run_id }))
            .unwrap();
        assert_eq!(cancelled["status"], "cancelled");
        assert_eq!(cancelled["steps"][0]["status"], "cancelled");

        let approvals = app
            .dispatch("agent.approvals.list", json!({ "status": "all" }))
            .unwrap();
        let item = approvals["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["runId"] == run_id)
            .unwrap();
        assert_eq!(item["status"], "expired");
        let error = app
            .dispatch(
                "agent.approvals.decide",
                json!({ "id": item["id"], "decision": "approve", "reason": "" }),
            )
            .unwrap_err();
        assert_eq!(error.code, "CONFLICT");
    }

    #[test]
    fn runtime_cancel_marks_running_as_cancelling() {
        let app = app();
        let steps = json!([
            { "tool": "overview.get", "args": {}, "status": "queued", "result": null, "error": "", "at": "" }
        ]);
        let steps_json = serde_json::to_string(&steps).unwrap();
        let run_id = app
            .store()
            .write(|conn| {
                conn.execute(
                    "INSERT INTO agent_run_log (started_at, task, outcome, steps_json)
                     VALUES (?1, '运行中取消', 'running', ?2)",
                    rusqlite::params![chrono::Utc::now().to_rfc3339(), steps_json],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .unwrap();
        let cancelled = app
            .dispatch("agent.runs.cancel", json!({ "id": run_id.to_string() }))
            .unwrap();
        assert_eq!(cancelled["status"], "cancelling");
        let again = app
            .dispatch("agent.runs.cancel", json!({ "id": run_id.to_string() }))
            .unwrap();
        assert_eq!(again["status"], "cancelling");
    }

    #[test]
    fn runtime_retry_creates_new_run_and_preserves_old() {
        let app = app();
        let run = app
            .dispatch(
                "agent.runs.start",
                json!({
                    "task": "重试写运行",
                    "steps": [{ "tool": "assets.create", "args": {
                        "name": "重试资产", "kind": "other", "platform": "", "value": "", "note": ""
                    }}]
                }),
            )
            .unwrap();
        let old_id = run["id"].as_str().unwrap().to_string();
        let approvals = app
            .dispatch("agent.approvals.list", json!({ "status": "pending" }))
            .unwrap();
        let approval_id = approvals["items"][0]["id"].as_str().unwrap().to_string();
        app.dispatch(
            "agent.approvals.decide",
            json!({ "id": approval_id, "decision": "reject", "reason": "先不建" }),
        )
        .unwrap();
        let old = app
            .dispatch("agent.runs.get", json!({ "id": old_id }))
            .unwrap();
        assert_eq!(old["status"], "rejected");

        let retried = app
            .dispatch("agent.runs.retry", json!({ "id": old_id }))
            .unwrap();
        assert_ne!(retried["id"], old_id);
        assert_eq!(retried["status"], "waiting_approval");
        let new_id = retried["id"].as_str().unwrap().to_string();
        let approvals = app
            .dispatch("agent.approvals.list", json!({ "status": "pending" }))
            .unwrap();
        let approval_id = approvals["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["runId"] == new_id)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        app.dispatch(
            "agent.approvals.decide",
            json!({ "id": approval_id, "decision": "approve", "reason": "同意重试" }),
        )
        .unwrap();
        let new = app
            .dispatch("agent.runs.get", json!({ "id": new_id }))
            .unwrap();
        assert_eq!(new["status"], "succeeded");
        let old = app
            .dispatch("agent.runs.get", json!({ "id": old_id }))
            .unwrap();
        assert_eq!(old["status"], "rejected");
    }

    #[test]
    fn saved_smtp_connection_delivers_the_outbox() {
        use std::io::{BufRead, BufReader, Write};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            socket.write_all(b"220 local\r\n").unwrap();
            let mut data_mode = false;
            let mut body = String::new();
            let mut line = String::new();
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap() == 0 {
                    break;
                }
                if data_mode {
                    if line.trim_end() == "." {
                        socket.write_all(b"250 queued\r\n").unwrap();
                        data_mode = false;
                    } else {
                        body.push_str(&line);
                    }
                    continue;
                }
                let command = line.trim_end().to_ascii_uppercase();
                if command.starts_with("EHLO") {
                    socket
                        .write_all(b"250-localhost\r\n250-8BITMIME\r\n250 OK\r\n")
                        .unwrap();
                } else if command.starts_with("MAIL") || command.starts_with("RCPT") {
                    socket.write_all(b"250 OK\r\n").unwrap();
                } else if command == "DATA" {
                    socket.write_all(b"354 go ahead\r\n").unwrap();
                    data_mode = true;
                } else if command == "QUIT" {
                    socket.write_all(b"221 bye\r\n").unwrap();
                    break;
                } else {
                    socket.write_all(b"250 OK\r\n").unwrap();
                }
            }
            body
        });
        let app =
            Application::with_config_key(Arc::new(Store::open_in_memory(None).unwrap()), [9u8; 32]);
        app.dispatch(
            "connections.upsert",
            json!({
                "kind": "smtp",
                "label": "outbox",
                "endpoint": addr.to_string(),
                "from": "sender@example.com",
                "security": "none",
                "enabled": true
            }),
        )
        .unwrap();
        app.store()
            .write(|conn| {
                conn.execute(
                    "INSERT INTO notification_outbox (created_at, recipient, subject, body) VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![
                        "2026-11-20T00:00:00+00:00",
                        "heir@example.com",
                        "遗产交接",
                        "请查收这份执行清单。"
                    ],
                )?;
                Ok(())
            })
            .unwrap();
        let result = app.notifications_send(json!({})).unwrap();
        assert_eq!(result["configured"], true);
        assert_eq!(result["sent"], 1);
        let body = worker.join().unwrap();
        assert!(body.contains("heir@example.com"));
        assert!(body
            .to_ascii_lowercase()
            .contains("content-type: text/plain; charset=utf-8"));
    }

    #[test]
    fn diagnostics_export_reports_valid_chain_without_row_values() {
        let app = app();
        let data = app.dispatch("diagnostics.export", json!({})).unwrap();
        assert_eq!(data["audit"]["valid"], true);
        assert_eq!(data["store"]["schema_version"], 22);
        assert_eq!(data["store"]["table_count"], 34);
        assert!(data["rows"].get("audit_log").is_some());
        let text = data.to_string();
        assert!(!text.contains("secret_value"));
    }

    #[test]
    fn checkin_updates_trigger() {
        let app = app();
        let data = app.dispatch("trigger.checkin", json!({})).unwrap();
        assert_eq!(data["status"], "ok");
        assert!(data["nextCheckAt"].as_str().unwrap().len() > 10);
    }

    #[test]
    fn checkin_link_token_is_single_use_and_resets_trigger() {
        let app = app();
        app.dispatch(
            "trigger.configure",
            json!({ "enabled": true, "days": 1, "pauseDays": 0 }),
        )
        .unwrap();
        app.store()
            .write(|conn| {
                conn.execute(
                    "UPDATE dms_config SET last_check_in='2020-01-01T00:00:00+00:00' WHERE id=1",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let evaluated = app.dispatch("trigger.evaluate", json!({})).unwrap();
        assert_eq!(evaluated["status"], "triggered");

        let token = app
            .store()
            .write(|conn| {
                Ok(digilegacy_domains::checkin::issue_token(
                    conn,
                    "2026-01-01T00:00:00+00:00",
                )?)
            })
            .unwrap();
        assert_eq!(app.checkin_link_state(&token).unwrap()["valid"], true);
        assert_eq!(
            app.checkin_link_state("not-a-real-token").unwrap()["valid"],
            false
        );

        let result = app.checkin_via_token(&token).unwrap();
        assert_eq!(result["status"], "ok");
        assert_eq!(
            app.checkin_link_state(&token).unwrap()["valid"],
            false,
            "签到成功后令牌立即作废"
        );
        assert!(
            app.checkin_via_token(&token).is_err(),
            "同一链接不能二次签到"
        );

        let plan = app.dispatch("plan.get", json!({})).unwrap();
        assert_eq!(plan["trigger"]["status"], "armed");
        assert_eq!(plan["trigger"]["triggeredAt"], "");
    }

    #[test]
    fn profile_set_keeps_or_clears_holder_email_for_reminders() {
        let app = app();
        let with_email = app
            .dispatch(
                "plan.profile.set",
                json!({ "name": "林知远", "email": " holder@example.com " }),
            )
            .unwrap();
        assert_eq!(with_email["holder"]["email"], "holder@example.com");

        let kept = app
            .dispatch("plan.profile.set", json!({ "name": "林知远" }))
            .unwrap();
        assert_eq!(kept["holder"]["email"], "holder@example.com");

        let cleared = app
            .dispatch("plan.profile.set", json!({ "name": "林知远", "email": "" }))
            .unwrap();
        assert_eq!(cleared["holder"]["email"], "");

        let rejected = app.dispatch(
            "plan.profile.set",
            json!({ "name": "林知远", "email": "not-an-email" }),
        );
        assert!(rejected.is_err());
    }

    #[test]
    fn trigger_lifecycle_configures_evaluates_and_records_events() {
        let app = app();
        let configured = app
            .dispatch(
                "trigger.configure",
                json!({ "enabled": true, "days": 1, "pauseDays": 0 }),
            )
            .unwrap();
        assert_eq!(configured["status"], "armed");

        app.store()
            .write(|conn| {
                conn.execute(
                    "UPDATE dms_config SET last_check_in='2020-01-01T00:00:00+00:00' WHERE id=1",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let evaluated = app.dispatch("trigger.evaluate", json!({})).unwrap();
        assert_eq!(evaluated["status"], "triggered");
        assert_eq!(evaluated["stage"], 1);

        let events = app
            .dispatch("trigger.events.list", json!({ "limit": 20 }))
            .unwrap();
        assert!(events["total"].as_i64().unwrap() >= 2);
        assert!(events["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|event| event["kind"] == "stage1"));

        app.dispatch("trigger.checkin", json!({})).unwrap();
        let plan = app.dispatch("plan.get", json!({})).unwrap();
        assert_eq!(plan["trigger"]["status"], "armed");
        assert_eq!(plan["trigger"]["triggeredAt"], "");
    }

    #[test]
    fn attachments_roundtrip_encrypt_audit_and_require_key() {
        let app =
            Application::with_config_key(Arc::new(Store::open_in_memory(None).unwrap()), [7u8; 32]);
        let asset = app
            .dispatch(
                "assets.create",
                json!({ "name": "邮箱", "kind": "account" }),
            )
            .unwrap();
        let asset_id = asset["id"].as_str().unwrap().to_string();
        let plain = BASE64_STANDARD.encode(b"account recovery note");
        let created = app
            .dispatch(
                "assets.attachments.create",
                json!({
                    "assetId": asset_id,
                    "name": "../recovery.txt",
                    "mime": "text/plain",
                    "contentBase64": plain,
                }),
            )
            .unwrap();
        assert_eq!(created["name"], "recovery.txt");
        assert_eq!(created["size"], 21);
        let listed = app
            .dispatch("assets.attachments.list", json!({ "assetId": asset_id }))
            .unwrap();
        assert_eq!(listed["total"], 1);
        assert_eq!(listed["items"][0]["id"], created["id"]);
        let content = app
            .dispatch("assets.attachments.get", json!({ "id": created["id"] }))
            .unwrap();
        assert_eq!(content["contentBase64"], plain);
        let stored: String = app
            .store()
            .read(|conn| {
                conn.query_row(
                    "SELECT content_enc FROM asset_attachments WHERE id = 1",
                    [],
                    |row| row.get(0),
                )
            })
            .unwrap();
        assert!(
            stored.starts_with("enc:v2:"),
            "attachment must be encrypted at rest"
        );
        assert_ne!(stored, plain);
        assert!(app
            .dispatch("assets.attachments.get", json!({ "id": created["id"] }))
            .is_ok());
        let deleted = app
            .dispatch("assets.attachments.delete", json!({ "id": created["id"] }))
            .unwrap();
        assert_eq!(deleted["deleted"], true);
        assert_eq!(
            app.dispatch("assets.attachments.list", json!({ "assetId": asset_id }))
                .unwrap()["total"],
            0
        );
        let kept = app
            .dispatch(
                "assets.attachments.create",
                json!({
                    "assetId": asset_id,
                    "name": "x.txt",
                    "mime": "text/plain",
                    "contentBase64": plain,
                }),
            )
            .unwrap();
        assert_eq!(kept["name"], "x.txt");
        let audit = app.dispatch("audit.list", json!({ "limit": 50 })).unwrap();
        let kinds: Vec<&str> = audit["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["kind"].as_str())
            .collect();
        assert!(kinds.contains(&"asset.attachment.create"));
        assert!(kinds.contains(&"asset.attachment.download"));
        assert!(kinds.contains(&"asset.attachment.delete"));

        app.dispatch(
            "assets.update",
            json!({ "id": asset_id, "name": "邮箱", "kind": "account", "status": "archived" }),
        )
        .unwrap();
        app.dispatch("assets.delete", json!({ "id": asset_id, "confirm": true }))
            .unwrap();
        let remaining: i64 = app
            .store()
            .read(|conn| {
                conn.query_row(
                    "SELECT count(*) FROM asset_attachments WHERE asset_id = 1",
                    [],
                    |row| row.get(0),
                )
            })
            .unwrap();
        assert_eq!(remaining, 0, "deleting an asset cascades its attachments");

        let keyless = Application::new(Arc::new(Store::open_in_memory(None).unwrap()));
        let keyless_asset = keyless
            .dispatch(
                "assets.create",
                json!({ "name": "邮箱", "kind": "account" }),
            )
            .unwrap();
        let missing = keyless
            .dispatch(
                "assets.attachments.create",
                json!({
                    "assetId": keyless_asset["id"],
                    "name": "x.txt",
                    "mime": "text/plain",
                    "contentBase64": plain,
                }),
            )
            .unwrap_err();
        assert_eq!(missing.code, "CONFIG_KEY_MISSING");
    }

    #[test]
    fn checkpoint_commands_create_list_verify_export_and_schedule_restore() {
        let dir = std::env::temp_dir().join(format!(
            "dgl_app_ckpt_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("live.db");
        let store = Store::open(&db, None).unwrap();
        let app = Application::with_config_key(Arc::new(store), [5u8; 32]);
        let created = app
            .dispatch("security.checkpoint.create", json!({ "label": "升级前" }))
            .unwrap();
        assert_eq!(created["label"], "升级前");
        assert_eq!(created["schemaVersion"], 22);
        assert!(created.get("dbPath").is_none(), "server paths stay private");
        let id = created["id"].as_str().unwrap().to_string();
        let list = app.dispatch("security.checkpoint.list", json!({})).unwrap();
        assert_eq!(list["total"], 1);
        let verify = app
            .dispatch("security.checkpoint.verify", json!({ "id": id }))
            .unwrap();
        assert_eq!(verify["verified"], true);
        let export = app
            .dispatch("security.checkpoint.export", json!({ "id": id }))
            .unwrap();
        assert!(export["databaseBase64"].as_str().unwrap().len() > 100);
        assert_eq!(export["manifest"]["schema_version"], 22);
        let scheduled = app
            .dispatch("security.checkpoint.restore", json!({ "id": id }))
            .unwrap();
        assert_eq!(scheduled["scheduled"], true);
        assert_eq!(scheduled["restartRequired"], true);
        assert!(checkpoint::pending_restore(&dir).is_some());
        let after = app.dispatch("security.checkpoint.list", json!({})).unwrap();
        assert_eq!(after["pendingRestore"]["checkpointId"], id);
        assert_eq!(after["pendingRestore"]["restartRequired"], true);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn audit_verify_anchors_tracks_rollback_and_reanchor_accepts_restored_chain() {
        let dir = std::env::temp_dir().join(format!(
            "dgl_app_audit_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("live.db");
        let store = Store::open(&db, None).unwrap();
        let app = Application::with_config_key(Arc::new(store), [5u8; 32]);

        // Empty chain: nothing to anchor, nothing written on disk.
        let empty = app.dispatch("audit.verify", json!({})).unwrap();
        assert_eq!(empty["valid"], true);
        assert_eq!(empty["checked"], 0);
        assert_eq!(empty["headId"], "");
        assert_eq!(empty["anchorStatus"], "none");
        assert!(empty["anchorId"].is_null());
        assert!(!anchor::anchor_path(&dir).exists());

        // First non-empty verification anchors the head outside the database.
        app.audit("test.event", "one").unwrap();
        let first = app.dispatch("audit.verify", json!({})).unwrap();
        assert_eq!(first["valid"], true);
        assert_eq!(first["anchorStatus"], "created");
        assert_eq!(first["headId"], "1");
        assert_eq!(first["anchorId"], "1");
        assert_eq!(first["headHash"], first["anchorHash"]);
        let hash1 = first["headHash"].as_str().unwrap().to_string();
        assert_eq!(hash1.len(), 64);
        let stored = anchor::read_anchor(&dir).expect("anchor file");
        assert_eq!(stored.id, 1);
        assert_eq!(stored.hash, hash1);
        assert!(anchor::anchor_path(&dir).starts_with(&dir));

        // Unchanged chain: ok, anchor untouched.
        let again = app.dispatch("audit.verify", json!({})).unwrap();
        assert_eq!(again["anchorStatus"], "ok");
        assert_eq!(again["anchorId"], "1");
        assert_eq!(again["anchorHash"], first["anchorHash"]);

        // New entries move the anchor forward.
        app.audit("test.event", "two").unwrap();
        let advanced = app.dispatch("audit.verify", json!({})).unwrap();
        assert_eq!(advanced["anchorStatus"], "advanced");
        assert_eq!(advanced["headId"], "2");
        assert_eq!(advanced["anchorId"], "2");
        assert_eq!(advanced["anchorHash"], advanced["headHash"]);
        app.audit("test.event", "three").unwrap();
        let third = app.dispatch("audit.verify", json!({})).unwrap();
        assert_eq!(third["anchorStatus"], "advanced");
        assert_eq!(third["anchorId"], "3");
        let hash3 = anchor::read_anchor(&dir).unwrap().hash;

        // Simulate a restore of an older copy: the anchored row 3 is gone but
        // the remaining chain is still internally valid -> rollback.
        app.store
            .write(|conn| {
                conn.execute("DELETE FROM audit_log WHERE id >= 3", [])?;
                Ok(())
            })
            .unwrap();
        let rollback = app.dispatch("audit.verify", json!({})).unwrap();
        assert_eq!(rollback["valid"], false);
        assert_eq!(rollback["chainValid"], true);
        assert_eq!(rollback["checked"], 2);
        assert_eq!(rollback["headId"], "2");
        assert_eq!(rollback["anchorStatus"], "rollback");
        assert_eq!(rollback["anchorId"], "3");
        assert_eq!(rollback["anchorHash"].as_str().unwrap(), hash3);
        // The old anchor stays on disk until someone explicitly accepts the new head.
        assert_eq!(anchor::read_anchor(&dir).unwrap().id, 3);

        // Re-anchoring is a write: it records itself in the chain and anchors the new head.
        let reanchor = app.dispatch("audit.reanchor", json!({})).unwrap();
        assert_eq!(reanchor["valid"], true);
        assert_eq!(reanchor["anchorStatus"], "reanchored");
        let new_head: i64 = reanchor["headId"].as_str().unwrap().parse().unwrap();
        assert!(new_head >= 3);
        assert_eq!(reanchor["anchorId"], reanchor["headId"]);
        assert_eq!(anchor::read_anchor(&dir).unwrap().id, new_head);
        let list = app
            .dispatch("audit.list", json!({ "kind": "audit.reanchor" }))
            .unwrap();
        assert_eq!(list["total"], 1);
        let subject = list["items"][0]["subject"].as_str().unwrap();
        assert!(subject.contains("previous=#3"), "{subject}");
        assert!(
            subject.contains(&format!("hash={}…", &hash3[..12])),
            "{subject}"
        );
        let after = app.dispatch("audit.verify", json!({})).unwrap();
        assert_eq!(after["valid"], true);
        assert_eq!(after["anchorStatus"], "ok");
        assert_eq!(after["anchorId"], reanchor["headId"]);

        // Tampering breaks the chain itself: verification reports the row and re-anchor refuses.
        app.store
            .write(|conn| {
                conn.execute("UPDATE audit_log SET subject = 'tampered' WHERE id = 1", [])?;
                Ok(())
            })
            .unwrap();
        let broken = app.dispatch("audit.verify", json!({})).unwrap();
        assert_eq!(broken["valid"], false);
        assert_eq!(broken["chainValid"], false);
        assert_eq!(broken["brokenAt"], "1");
        let refused = app.dispatch("audit.reanchor", json!({})).unwrap_err();
        assert_eq!(refused.code, "CONFLICT");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn checkpoint_drill_restores_into_a_scratch_dir_without_touching_the_live_store() {
        let dir = std::env::temp_dir().join(format!(
            "dgl_app_drill_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("live.db");
        let store = Store::open(&db, None).unwrap();
        let app = Application::with_config_key(Arc::new(store), [5u8; 32]);
        app.audit("test.event", "before-checkpoint").unwrap();
        let created = app
            .dispatch("security.checkpoint.create", json!({ "label": "演练前" }))
            .unwrap();
        let id = created["id"].as_str().unwrap().to_string();
        // Entries after the checkpoint must not leak into the drilled copy.
        app.audit("test.event", "after-checkpoint").unwrap();
        let drill = app
            .dispatch("security.checkpoint.drill", json!({ "id": id }))
            .unwrap();
        assert_eq!(drill["id"], id);
        assert_eq!(drill["ok"], true);
        assert_eq!(drill["integrity"], "ok");
        assert_eq!(drill["schemaVersion"], 22);
        assert_eq!(drill["tables"], 34);
        assert_eq!(drill["auditValid"], true);
        assert_eq!(drill["auditChecked"], 1);
        assert_eq!(drill["auditHead"].as_str().unwrap().len(), 64);
        // The live store keeps its own newer chain and the checkpoint list.
        let live = app.dispatch("audit.verify", json!({})).unwrap();
        // checkpoint.create records itself in the live chain right after snapshotting.
        assert_eq!(live["checked"], 3);
        assert_eq!(
            app.dispatch("security.checkpoint.list", json!({})).unwrap()["total"],
            1
        );
        let missing = app
            .dispatch(
                "security.checkpoint.drill",
                json!({ "id": "20990101-000000-000000" }),
            )
            .unwrap_err();
        assert!(!missing.code.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn demo_flow_loads_checkup_trigger_and_family_page_then_resets() {
        let app = app();
        let initial = app.dispatch("demo.status", json!({})).unwrap();
        assert_eq!(initial["demoMode"], false);
        assert_eq!(initial["hasData"], false);

        let loaded = app.dispatch("demo.load", json!({})).unwrap();
        assert_eq!(loaded["demoMode"], true);
        assert_eq!(loaded["hasData"], true);
        assert_eq!(loaded["holderName"], "林建国");
        assert_eq!(loaded["sampleAssets"], 6);
        assert_eq!(loaded["sampleHeirs"], 2);
        assert_eq!(loaded["triggered"], false);

        let checkup = app.dispatch("handoff.checkup", json!({})).unwrap();
        assert_eq!(checkup["score"], 81);
        assert_eq!(checkup["assetsScanned"], 6);
        assert_eq!(checkup["assetsReady"], 5);
        assert_eq!(checkup["heirsReady"], 1);
        assert_eq!(checkup["findings"].as_array().unwrap().len(), 3);
        assert_eq!(checkup["fixSteps"].as_array().unwrap().len(), 1);
        assert_eq!(checkup["fixSteps"][0]["tool"], "assets.update");

        let triggered = app.dispatch("demo.trigger", json!({})).unwrap();
        let family_path = triggered["familyPath"].as_str().unwrap();
        assert!(family_path.starts_with("/family/"));
        assert_eq!(triggered["events"], 4);
        assert!(triggered["notifications"].as_i64().unwrap() >= 2);
        let token = family_path.trim_start_matches("/family/").to_string();
        let html = app.family_handoff(&token).unwrap();
        assert!(
            html.contains("林建国"),
            "family page should name the holder"
        );
        assert!(
            html.contains("云端家庭照片"),
            "family page should list the active assets"
        );

        let reset = app.dispatch("demo.reset", json!({})).unwrap();
        assert_eq!(reset["triggered"], false);
        assert_eq!(reset["familyPath"], "");
        assert!(
            app.family_handoff(&token).is_err(),
            "reset must revoke the old link"
        );
        assert_eq!(
            app.dispatch("handoff.checkup", json!({})).unwrap()["score"],
            81
        );
    }

    #[test]
    fn demo_load_refuses_to_overwrite_real_records() {
        let app = app();
        app.dispatch(
            "assets.create",
            json!({ "name": "真实邮箱", "kind": "account", "value": "100" }),
        )
        .unwrap();
        let error = app.dispatch("demo.load", json!({})).unwrap_err();
        assert_eq!(error.code, "INVALID_ARGS");
        let assets = app.dispatch("assets.list", json!({})).unwrap();
        assert_eq!(assets["total"], 1);
        let reset = app.dispatch("demo.reset", json!({})).unwrap_err();
        assert_eq!(reset.code, "INVALID_ARGS");
        assert_eq!(assets["items"][0]["name"], "真实邮箱");
    }

    #[test]
    fn demo_checkup_fix_runs_through_agent_approval_and_updates_score() {
        let app = app();
        app.dispatch("demo.load", json!({})).unwrap();
        let checkup = app.dispatch("handoff.checkup", json!({})).unwrap();
        let fix_steps = checkup["fixSteps"].as_array().unwrap().clone();
        let steps: Vec<Value> = fix_steps
            .iter()
            .map(|step| json!({ "tool": step["tool"], "args": step["args"] }))
            .collect();
        let run = app
            .dispatch(
                "agent.runs.start",
                json!({ "task": "修复交接体检发现的问题", "steps": steps, "maxWriteSteps": 2 }),
            )
            .unwrap();
        assert_eq!(run["status"], "waiting_approval");
        let run_id = run["id"].as_str().unwrap().to_string();
        let approvals = app
            .dispatch("agent.approvals.list", json!({ "status": "pending" }))
            .unwrap();
        let approval = approvals["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["runId"] == run_id)
            .expect("fix should create one pending approval")
            .clone();
        assert_eq!(approval["tool"], "assets.update");
        let approval_id = approval["id"].as_str().unwrap().to_string();
        let decided = app
            .dispatch(
                "agent.approvals.decide",
                json!({ "id": approval_id, "decision": "approve", "reason": "演示审批" }),
            )
            .unwrap();
        assert_eq!(decided["status"], "approved");
        let detail = app
            .dispatch("agent.runs.get", json!({ "id": run_id }))
            .unwrap();
        assert_eq!(detail["status"], "succeeded");
        let after = app.dispatch("handoff.checkup", json!({})).unwrap();
        assert_eq!(after["score"], 89);
        assert_eq!(after["assetsReady"], 6);
        assert_eq!(after["fixSteps"].as_array().unwrap().len(), 0);
        assert_eq!(after["findings"].as_array().unwrap().len(), 2);
        let asset = app
            .dispatch("assets.get", json!({ "id": asset_id_for(&after, &app) }))
            .unwrap();
        assert_eq!(asset["beneficiary"], "林晓梅");
        assert_eq!(asset["beneficiaryContact"], "xiaomei.lin@example.com");
    }

    fn asset_id_for(_after: &Value, app: &Application) -> String {
        let page = app
            .dispatch("assets.list", json!({ "q": "云端家庭照片" }))
            .unwrap();
        page["items"][0]["id"].as_str().unwrap().to_string()
    }

    #[test]
    fn checkpoint_import_validates_package_and_schedules_restore() {
        let dir = std::env::temp_dir().join(format!(
            "dgl_ckpt_import_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let key = [8u8; 32];
        let store = Store::open(dir.join("live.db"), Some(&key)).unwrap();
        let app = Application {
            store: Arc::new(store),
            config_key: None,
            db_key: Some(Zeroizing::new(key)),
            unlock_guard: Arc::new(Mutex::new(UnlockGuard::default())),
        };
        let created = app
            .dispatch("security.checkpoint.create", json!({ "label": "导出源" }))
            .unwrap();
        let id = created["id"].as_str().unwrap().to_string();
        let exported = app
            .dispatch("security.checkpoint.export", json!({ "id": id }))
            .unwrap();
        let imported = app
            .dispatch(
                "security.checkpoint.import",
                json!({
                    "fileName": exported["fileName"],
                    "manifest": exported["manifest"],
                    "databaseBase64": exported["databaseBase64"],
                }),
            )
            .unwrap();
        assert_eq!(imported["scheduled"], true);
        assert_eq!(imported["restartRequired"], true);
        assert_eq!(imported["schemaVersion"], 22);
        let list = app.dispatch("security.checkpoint.list", json!({})).unwrap();
        assert_eq!(list["items"].as_array().unwrap().len(), 2);
        assert_eq!(
            list["pendingRestore"]["checkpointId"],
            imported["checkpointId"]
        );
        let audit = app.audit_list(json!({})).unwrap().to_string();
        assert!(audit.contains("backup.import"));

        let bad_base64 = app
            .dispatch(
                "security.checkpoint.import",
                json!({ "manifest": exported["manifest"], "databaseBase64": "!!!" }),
            )
            .unwrap_err();
        assert_eq!(bad_base64.code, "INVALID_ARGS");
        let mut wrong_schema = exported["manifest"].clone();
        wrong_schema["schema_version"] = json!(21);
        let bad_schema = app
            .dispatch(
                "security.checkpoint.import",
                json!({
                    "manifest": wrong_schema,
                    "databaseBase64": exported["databaseBase64"],
                }),
            )
            .unwrap_err();
        assert_eq!(bad_schema.code, "INVALID_ARGS");
        let mut tampered_manifest = exported["manifest"].clone();
        tampered_manifest["mac"] = json!("00".repeat(32));
        let bad_mac = app
            .dispatch(
                "security.checkpoint.import",
                json!({
                    "manifest": tampered_manifest,
                    "databaseBase64": exported["databaseBase64"],
                }),
            )
            .unwrap_err();
        assert_eq!(bad_mac.code, "INVALID_ARGS");
    }
    #[test]
    fn trusted_release_gates_handoff_and_family_claim_center_updates() {
        let app = app();
        app.dispatch("demo.load", json!({})).unwrap();
        let configured = app
            .dispatch(
                "deliver.release.configure",
                json!({
                    "enabled": true,
                    "quorum": 1,
                    "coolingHours": 0,
                    "verifiers": [{
                        "name": "王见证",
                        "relation": "同事",
                        "email": "witness@example.com"
                    }]
                }),
            )
            .unwrap();
        assert_eq!(configured["enabled"], true);
        let verify_path = configured["verifiers"][0]["verifyPath"]
            .as_str()
            .unwrap()
            .to_string();
        let token = verify_path.trim_start_matches("/verify/").to_string();

        // Simulate a missed check-in and an elapsed wait period.
        app.dispatch("trigger.configure", json!({ "enabled": true, "days": 1 }))
            .unwrap();
        let old = (chrono::Utc::now() - chrono::Duration::days(40)).to_rfc3339();
        app.store()
            .write(|conn| {
                conn.execute(
                    "UPDATE dms_config SET last_check_in=?1, triggered_at=?1, trigger_stage=1 WHERE id=1",
                    [&old],
                )?;
                Ok(())
            })
            .unwrap();
        let after_eval = app.dispatch("trigger.evaluate", json!({})).unwrap();
        assert_eq!(
            after_eval["stage"], 3,
            "stage 4 must wait for verifier + cooldown"
        );
        let handoff_before = app.dispatch("deliver.handoff.list", json!({})).unwrap();
        assert_eq!(handoff_before["released"], false);
        assert_eq!(handoff_before["links"].as_array().unwrap().len(), 0);

        let decided = app.release_decide(&token, "confirm").unwrap();
        assert_eq!(decided["state"], "released");
        let handoff_after = app.dispatch("deliver.handoff.list", json!({})).unwrap();
        assert_eq!(handoff_after["released"], true);
        let link_id = handoff_after["links"][0]["id"].as_i64().unwrap();

        // Pull the plaintext family token from the queued final notification.
        let notifications = app.dispatch("notifications.list", json!({})).unwrap();
        let bodies: Vec<String> = notifications["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["body"].as_str().map(ToOwned::to_owned))
            .collect();
        let family_token = bodies
            .iter()
            .flat_map(|body| body.split("/family/").skip(1))
            .map(|rest| {
                rest.chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                    .collect::<String>()
            })
            .find(|candidate| candidate.len() == 43)
            .expect("final notification contains a family token");

        let html = app.family_handoff(&family_token).unwrap();
        assert!(html.contains("认领案件中心"));
        assert!(html.contains("查看认领包"));
        assert!(html.contains("claimSecret"));
        let secret = html
            .split("name=\"claimSecret\" value=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("claim secret embedded in family page")
            .to_string();
        assert_eq!(secret.len(), 43);
        assert!(secret != family_token);

        let claim = app.dispatch("deliver.claim.get", json!({})).unwrap();
        let asset_id = claim["tasks"][0]["assetId"].as_str().unwrap().to_string();
        let updated = app
            .family_claim_submit(&family_token, &asset_id, "done", "已到账，办结", &secret)
            .unwrap();
        assert!(updated.contains("已办结"));
        let case = app.dispatch("deliver.claim.get", json!({})).unwrap();
        assert_eq!(case["done"], 1);
        assert_eq!(case["tasks"][0]["status"], "done");
        assert_eq!(case["tasks"][0]["updatedBy"], "family");

        // Owner console update path + audit trail.
        let owner = app
            .dispatch(
                "deliver.claim.update",
                json!({ "id": asset_id, "status": "blocked", "assignee": "林晓梅", "note": "等待补充材料" }),
            )
            .unwrap();
        assert_eq!(owner["counts"]["blocked"], 1);
        assert_eq!(owner["tasks"][0]["assignee"], "林晓梅");
        let audit = app
            .dispatch("audit.list", json!({ "kind": "handoff.claim.update" }))
            .unwrap();
        assert!(audit["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "handoff.claim.update"));
        let _ = link_id;
    }
}
