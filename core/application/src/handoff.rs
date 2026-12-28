//! DOM-08 family handoff use cases: status for the owner, revoke-all, and the
//! public read-only page the family opens with a bearer link.

use chrono::Utc;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

use digilegacy_domains::{claim, handoff, release, DomainError};
use digilegacy_foundation::PlatformError;

use crate::{deliver, map_domain, parse, Application};

pub const PASSCODE_MAX_FAILURES: u32 = 5;
pub const PASSCODE_WINDOW: Duration = Duration::from_secs(15 * 60);
pub const PASSCODE_BLOCK: Duration = Duration::from_secs(15 * 60);

/// Per-link failed-passcode throttle. Process-local: restarting the server
/// clears the counters, same trade-off as the vault unlock throttle.
#[derive(Debug)]
pub struct PasscodeGuard {
    failures: u32,
    window_start: Instant,
    blocked_until: Option<Instant>,
}

impl Default for PasscodeGuard {
    fn default() -> Self {
        Self {
            failures: 0,
            window_start: Instant::now(),
            blocked_until: None,
        }
    }
}

impl PasscodeGuard {
    /// Returns `Err(retryAfterSeconds)` while the link is blocked.
    pub fn check_at(&mut self, now: Instant) -> Result<(), u64> {
        if let Some(until) = self.blocked_until {
            if until > now {
                return Err((until - now).as_secs().max(1));
            }
            self.reset_at(now);
        }
        if now.duration_since(self.window_start) > PASSCODE_WINDOW {
            self.failures = 0;
            self.window_start = now;
        }
        Ok(())
    }

    /// Record a wrong passcode; returns true when this failure arms the block.
    pub fn fail_at(&mut self, now: Instant) -> bool {
        if now.duration_since(self.window_start) > PASSCODE_WINDOW {
            self.failures = 0;
            self.window_start = now;
        }
        self.failures += 1;
        if self.failures >= PASSCODE_MAX_FAILURES {
            self.blocked_until = Some(now + PASSCODE_BLOCK);
            self.failures = 0;
            return true;
        }
        false
    }

    pub fn reset_at(&mut self, now: Instant) {
        self.failures = 0;
        self.window_start = now;
        self.blocked_until = None;
    }
}

fn passcode_limited(seconds: u64, message: String) -> PlatformError {
    let mut error = PlatformError::new("RATE_LIMITED", message);
    error.details = Some(json!({ "retryAfterSeconds": seconds }));
    error
}

fn map_store(error: digilegacy_store::StoreError) -> PlatformError {
    map_domain(DomainError::Store(error))
}

impl Application {
    pub fn handoff_status(&self, _args: Value) -> Result<Value, PlatformError> {
        let view = handoff::status(self.store()).map_err(map_domain)?;
        let channel_configured = matches!(self.notification_target(), Ok(Some(_)));
        Ok(json!({
            "released": view.released,
            "triggerEnabled": view.trigger_enabled,
            "heirsWithEmail": view.heirs_with_email,
            "channelConfigured": channel_configured,
            "publicBaseUrl": handoff::public_base_url(),
            "passcodeEnabled": view.passcode_enabled,
            "links": view.links,
        }))
    }

    pub fn handoff_revoke(&self, _args: Value) -> Result<Value, PlatformError> {
        let at = Utc::now().to_rfc3339();
        let revoked = handoff::revoke_all(self.store(), &at).map_err(map_domain)?;
        self.audit(
            "deliver.handoff.revoke",
            &format!("by=owner;revoked={revoked}"),
        )?;
        Ok(json!({ "revoked": revoked, "revokedAt": at }))
    }

    /// Set or clear the optional family-link passcode. Empty means clear.
    pub fn handoff_set_passcode(&self, args: Value) -> Result<Value, PlatformError> {
        let raw = args.get("passcode").and_then(Value::as_str).unwrap_or("");
        let code = raw.trim();
        if !code.is_empty()
            && (!(handoff::PASSCODE_MIN_LEN..=handoff::PASSCODE_MAX_LEN).contains(&code.len())
                || !code.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(PlatformError::new(
                "INVALID_ARGS",
                "领取口令需为 6–12 位数字；留空或传空字符串可关闭口令",
            ));
        }
        let at = Utc::now().to_rfc3339();
        let value = if code.is_empty() { None } else { Some(code) };
        let enabled = self
            .store()
            .write(|conn| Ok(handoff::set_passcode(conn, value, &at)?))
            .map_err(map_store)?;
        if let Ok(mut guards) = self.passcode_guard() {
            guards.clear();
        }
        self.audit("deliver.handoff.passcode", &format!("enabled={enabled}"))?;
        Ok(json!({ "passcodeEnabled": enabled, "updatedAt": at }))
    }

    /// Owner-facing trusted-release view (verifier setup, confirmations, cooldown).
    pub fn release_status(&self, _args: Value) -> Result<Value, PlatformError> {
        release::view(self.store()).map_err(map_domain)
    }

    pub fn configure_release(&self, args: Value) -> Result<Value, PlatformError> {
        let input: release::ConfigureInput = parse(args)?;
        let view = release::configure(self.store(), &input).map_err(map_domain)?;
        self.audit(
            "release.configure",
            &format!(
                "enabled={};quorum={};coolingHours={};verifiers={}",
                input.enabled,
                input.quorum,
                input.cooling_hours,
                input.verifiers.len()
            ),
        )?;
        Ok(view)
    }

    /// Claim case center: all active assets with packs and task progress.
    pub fn claim_case(&self, _args: Value) -> Result<Value, PlatformError> {
        claim::case_view(self.store()).map_err(map_domain)
    }

    pub fn claim_update(&self, args: Value) -> Result<Value, PlatformError> {
        let input: claim::UpdateInput = parse(args)?;
        let asset_id = input.id.clone();
        let status = input.status.clone();
        let case = claim::update_task(self.store(), &input, "owner").map_err(map_domain)?;
        self.audit(
            "claim.task.update",
            &format!("asset={asset_id};status={status};by=owner"),
        )?;
        Ok(case)
    }

    pub fn release_prompt(&self, token: &str) -> Result<Value, PlatformError> {
        release::public_prompt(self.store(), token).map_err(map_domain)
    }

    pub fn release_decide(&self, token: &str, decision: &str) -> Result<Value, PlatformError> {
        let result = release::decide(self.store(), token, decision).map_err(map_domain)?;
        let kind = if decision == "confirm" {
            "release.verifier.confirm"
        } else {
            "release.verifier.decline"
        };
        let _ = self.audit(
            kind,
            &format!(
                "verifier={};state={}",
                result["verifierName"].as_str().unwrap_or("-"),
                result["state"].as_str().unwrap_or("-")
            ),
        );
        Ok(result)
    }

    /// Family claim update from the zero-script handoff page. The per-link
    /// action secret is issued only inside the rendered page after passcode
    /// verification; token resolution still enforces release/revoke/expiry.
    pub fn family_claim_submit(
        &self,
        token: &str,
        asset_id: &str,
        status: &str,
        note: &str,
        secret: &str,
    ) -> Result<String, PlatformError> {
        let resolved = self.family_resolve(token)?;
        claim::family_update(self.store(), resolved.id, secret, asset_id, status, note)
            .map_err(map_domain)?;
        let _ = self.audit(
            "handoff.claim.update",
            &format!("link={};asset={};status={}", resolved.id, asset_id, status),
        );
        let html =
            deliver::handoff_page_with_link(self.store(), &resolved.created_at, resolved.id)?;
        Ok(html)
    }

    fn family_resolve(&self, token: &str) -> Result<handoff::Resolved, PlatformError> {
        let status = self.security_status()?;
        if status["locked"].as_bool() == Some(true) {
            return Err(PlatformError::new(
                "VAULT_LOCKED",
                "保险库已锁定，领取页暂时关闭",
            ));
        }
        handoff::resolve(self.store(), token).map_err(map_domain)
    }

    fn family_render(&self, resolved: &handoff::Resolved) -> Result<String, PlatformError> {
        let html =
            deliver::handoff_page_with_link(self.store(), &resolved.created_at, resolved.id)?;
        let at = Utc::now().to_rfc3339();
        let count = handoff::record_access(self.store(), resolved.id, &at).map_err(map_domain)?;
        let _ = self.audit(
            "handoff.access",
            &format!("link={};count={count}", resolved.id),
        );
        Ok(html)
    }

    /// Render the read-only family page for a bearer token. When a passcode is
    /// configured the page is withheld (`AUTH_REQUIRED`) until
    /// `family_handoff_verify` succeeds. Not routed through `dispatch`.
    pub fn family_handoff(&self, token: &str) -> Result<String, PlatformError> {
        let resolved = self.family_resolve(token)?;
        let has_passcode = self
            .store()
            .read(handoff::passcode_enabled)
            .map_err(map_store)?;
        if has_passcode {
            return Err(PlatformError::new("AUTH_REQUIRED", "请输入家人领取口令"));
        }
        self.family_render(&resolved)
    }

    /// Verify the optional family passcode and render the page on success.
    pub fn family_handoff_verify(&self, token: &str, code: &str) -> Result<String, PlatformError> {
        let resolved = self.family_resolve(token)?;
        let key = resolved.id.to_string();
        let has_passcode = self
            .store()
            .read(handoff::passcode_enabled)
            .map_err(map_store)?;
        if has_passcode {
            let mut guards = self.passcode_guard()?;
            let guard = guards.entry(key.clone()).or_default();
            if let Err(seconds) = guard.check_at(Instant::now()) {
                return Err(passcode_limited(
                    seconds,
                    format!("口令尝试次数过多，请在 {seconds} 秒后重试"),
                ));
            }
        }
        let ok = self
            .store()
            .read(|conn| handoff::verify_passcode(conn, code))
            .map_err(map_store)?;
        if !ok {
            let now = Instant::now();
            let blocked = {
                let mut guards = self.passcode_guard()?;
                let guard = guards.entry(key.clone()).or_default();
                guard.fail_at(now)
            };
            let _ = self.audit(
                "handoff.passcode_failed",
                &format!("link={};locked={blocked}", resolved.id),
            );
            if blocked {
                return Err(passcode_limited(
                    PASSCODE_BLOCK.as_secs(),
                    format!(
                        "口令错误次数过多，请在 {} 秒后重新打开领取链接",
                        PASSCODE_BLOCK.as_secs()
                    ),
                ));
            }
            return Err(PlatformError::new(
                "AUTH_REQUIRED",
                "口令不正确，请重新输入",
            ));
        }
        if let Ok(mut guards) = self.passcode_guard() {
            if let Some(guard) = guards.get_mut(&key) {
                guard.reset_at(Instant::now());
            }
        }
        self.family_render(&resolved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn app() -> Application {
        Application::new(Arc::new(
            digilegacy_store::Store::open_in_memory(None).unwrap(),
        ))
    }

    fn enable(app: &Application) {
        app.store()
            .write(|conn| {
                conn.execute(
                    "UPDATE dms_config SET enabled=1, trigger_stage=4 WHERE id=1",
                    [],
                )?;
                conn.execute(
                    "INSERT INTO heirs (name,email,is_executor,created_at,updated_at)
                     VALUES ('林若岚','sister@example.com',1,'now','now')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
    }

    fn issue(app: &Application) -> String {
        app.store()
            .write(|conn| {
                Ok(
                    handoff::issue_for_event(conn, "2026-12-25T10:00:00+08:00", 1)?
                        .unwrap_or_default(),
                )
            })
            .unwrap()
    }

    #[test]
    fn status_reports_readiness_before_release() {
        let app = app();
        let status = app.handoff_status(json!({})).unwrap();
        assert_eq!(status["released"], false);
        assert_eq!(status["triggerEnabled"], false);
        assert_eq!(status["heirsWithEmail"], 0);
        assert_eq!(status["channelConfigured"], false);
        assert_eq!(status["publicBaseUrl"], "");
        assert!(status["links"].as_array().unwrap().is_empty());

        enable(&app);
        let released = app.handoff_status(json!({})).unwrap();
        assert_eq!(released["released"], true);
        assert_eq!(released["triggerEnabled"], true);
        assert_eq!(released["heirsWithEmail"], 1);
    }

    #[test]
    fn family_page_counts_access_and_revoke_closes_it() {
        let app = app();
        enable(&app);
        let token = issue(&app);
        let html = app.family_handoff(&token).unwrap();
        assert!(html.contains("noindex"));
        assert!(html.contains("林若岚"));
        let status = app.handoff_status(json!({})).unwrap();
        assert_eq!(status["links"][0]["useCount"], 1);
        assert!(!status["links"][0]["lastUsedAt"]
            .as_str()
            .unwrap()
            .is_empty());

        let revoked = app.handoff_revoke(json!({})).unwrap();
        assert_eq!(revoked["revoked"], 1);
        let error = app.family_handoff(&token).unwrap_err();
        assert_eq!(error.code, "NOT_FOUND");
        let status = app.handoff_status(json!({})).unwrap();
        assert!(!status["links"][0]["revokedAt"].as_str().unwrap().is_empty());

        let audit = app.audit_list(json!({})).unwrap();
        let text = audit.to_string();
        assert!(text.contains("handoff.access"));
        assert!(text.contains("deliver.handoff.revoke"));
        assert!(
            !text.contains(&token),
            "audit must never store the raw token"
        );
    }

    #[test]
    fn family_page_stays_closed_before_stage_four() {
        let app = app();
        let token = issue(&app);
        let error = app.family_handoff(&token).unwrap_err();
        assert_eq!(error.code, "CONFLICT");
        assert_eq!(error.http_status, 409);
    }

    #[test]
    fn passcode_gates_family_page_until_verified() {
        let app = app();
        enable(&app);
        let token = issue(&app);
        let set = app
            .handoff_set_passcode(json!({ "passcode": "246810" }))
            .unwrap();
        assert_eq!(set["passcodeEnabled"], true);
        let status = app.handoff_status(json!({})).unwrap();
        assert_eq!(status["passcodeEnabled"], true);

        let error = app.family_handoff(&token).unwrap_err();
        assert_eq!(error.code, "AUTH_REQUIRED");
        let error = app.family_handoff_verify(&token, "000000").unwrap_err();
        assert_eq!(error.code, "AUTH_REQUIRED");
        let status = app.handoff_status(json!({})).unwrap();
        assert_eq!(status["links"][0]["useCount"], 0);

        let html = app.family_handoff_verify(&token, "246810").unwrap();
        assert!(html.contains("林若岚"));
        let status = app.handoff_status(json!({})).unwrap();
        assert_eq!(status["links"][0]["useCount"], 1);

        let error = app
            .handoff_set_passcode(json!({ "passcode": "123" }))
            .unwrap_err();
        assert_eq!(error.code, "INVALID_ARGS");
        let cleared = app.handoff_set_passcode(json!({ "passcode": "" })).unwrap();
        assert_eq!(cleared["passcodeEnabled"], false);
        assert!(app.family_handoff(&token).is_ok());
        let audit = app.audit_list(json!({})).unwrap().to_string();
        assert!(audit.contains("deliver.handoff.passcode"));
        assert!(audit.contains("handoff.passcode_failed"));
        assert!(!audit.contains("246810"));
    }

    #[test]
    fn checkin_revokes_issued_links() {
        let app = app();
        enable(&app);
        let token = issue(&app);
        app.checkin().unwrap();
        let error = app.family_handoff(&token).unwrap_err();
        assert_eq!(error.code, "NOT_FOUND");
    }

    #[test]
    fn passcode_guard_locks_after_five_failures_and_recovers_after_window() {
        let mut guard = PasscodeGuard::default();
        let t0 = Instant::now();
        guard.reset_at(t0);
        for attempt in 0..4 {
            assert!(!guard.fail_at(t0 + Duration::from_secs(attempt)));
            assert!(guard.check_at(t0 + Duration::from_secs(attempt)).is_ok());
        }
        assert!(guard.fail_at(t0 + Duration::from_secs(10)));
        let retry = guard.check_at(t0 + Duration::from_secs(11)).unwrap_err();
        assert!(retry > 0 && retry <= PASSCODE_BLOCK.as_secs());
        // Even a correct passcode must not be accepted while blocked: check_at
        // is called before verification in `family_handoff_verify`.
        assert!(guard
            .check_at(t0 + Duration::from_secs(10) + PASSCODE_BLOCK - Duration::from_secs(1))
            .is_err());
        assert!(guard
            .check_at(t0 + Duration::from_secs(10) + PASSCODE_BLOCK + Duration::from_secs(1))
            .is_ok());
        assert!(
            !guard.fail_at(t0 + Duration::from_secs(10) + PASSCODE_BLOCK + Duration::from_secs(2))
        );
    }

    #[test]
    fn passcode_throttle_locks_fifth_failure_and_ignores_correct_code_while_locked() {
        let app = app();
        enable(&app);
        let token = issue(&app);
        app.handoff_set_passcode(json!({ "passcode": "246810" }))
            .unwrap();
        for _ in 0..4 {
            let error = app.family_handoff_verify(&token, "000000").unwrap_err();
            assert_eq!(error.code, "AUTH_REQUIRED");
        }
        let fifth = app.family_handoff_verify(&token, "000000").unwrap_err();
        assert_eq!(fifth.code, "RATE_LIMITED");
        assert_eq!(fifth.http_status, 429);
        assert!(
            fifth
                .details
                .as_ref()
                .and_then(|d| d.get("retryAfterSeconds"))
                .and_then(Value::as_u64)
                .unwrap()
                > 0
        );
        let blocked = app.family_handoff_verify(&token, "246810").unwrap_err();
        assert_eq!(blocked.code, "RATE_LIMITED");
        let status = app.handoff_status(json!({})).unwrap();
        assert_eq!(status["links"][0]["useCount"], 0);
        // Updating/clearing the passcode from the owner console resets the throttle.
        app.handoff_set_passcode(json!({ "passcode": "246810" }))
            .unwrap();
        let html = app.family_handoff_verify(&token, "246810").unwrap();
        assert!(html.contains("林若岚"));
    }
}
