//! DOM-08 family handoff use cases: status for the owner, revoke-all, and the
//! public read-only page the family opens with a bearer link.

use chrono::Utc;
use serde_json::{json, Value};

use digilegacy_domains::{handoff, DomainError};
use digilegacy_foundation::PlatformError;

use crate::{deliver, map_domain, Application};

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
        self.audit("deliver.handoff.passcode", &format!("enabled={enabled}"))?;
        Ok(json!({ "passcodeEnabled": enabled, "updatedAt": at }))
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
        let html = deliver::handoff_page(self.store(), &resolved.created_at)?;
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
        let ok = self
            .store()
            .read(|conn| handoff::verify_passcode(conn, code))
            .map_err(map_store)?;
        if !ok {
            let _ = self.audit("handoff.passcode_failed", &format!("link={}", resolved.id));
            return Err(PlatformError::new(
                "AUTH_REQUIRED",
                "口令不正确，请重新输入",
            ));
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
}
