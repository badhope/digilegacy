//! DOM-08 family handoff use cases: status for the owner, revoke-all, and the
//! public read-only page the family opens with a bearer link.

use chrono::Utc;
use serde_json::{json, Value};

use digilegacy_domains::handoff;
use digilegacy_foundation::PlatformError;

use crate::{deliver, map_domain, Application};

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

    /// Render the read-only family page for a bearer token. Not routed through
    /// `dispatch`: the token itself is the credential, and the response is HTML.
    pub fn family_handoff(&self, token: &str) -> Result<String, PlatformError> {
        let status = self.security_status()?;
        if status["locked"].as_bool() == Some(true) {
            return Err(PlatformError::new(
                "VAULT_LOCKED",
                "保险库已锁定，领取页暂时关闭",
            ));
        }
        let resolved = handoff::resolve(self.store(), token).map_err(map_domain)?;
        let html = deliver::handoff_page(self.store(), &resolved.created_at)?;
        let at = Utc::now().to_rfc3339();
        let count = handoff::record_access(self.store(), resolved.id, &at).map_err(map_domain)?;
        let _ = self.audit(
            "handoff.access",
            &format!("link={};count={count}", resolved.id),
        );
        Ok(html)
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
    fn checkin_revokes_issued_links() {
        let app = app();
        enable(&app);
        let token = issue(&app);
        app.checkin().unwrap();
        let error = app.family_handoff(&token).unwrap_err();
        assert_eq!(error.code, "NOT_FOUND");
    }
}
