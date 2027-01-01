//! Audit anchor (R4, after immudb's client state file).
//!
//! The anchor is the last audit-chain head a verification proved intact. It is
//! stored next to the live database, **outside** it, so restoring an older
//! checkpoint cannot silently roll the anchor back: the next verification
//! compares the stored `(id, hash)` with the chain and reports a rollback when
//! the anchored entry is gone or its hash changed.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Result, StoreError};

pub const ANCHOR_FILE: &str = "audit-anchor.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuditAnchor {
    pub id: i64,
    pub hash: String,
    pub verified_at: String,
}

pub fn anchor_path(dir: &Path) -> PathBuf {
    dir.join(ANCHOR_FILE)
}

/// Missing or unreadable anchor files read as "no anchor yet".
pub fn read_anchor(dir: &Path) -> Option<AuditAnchor> {
    let bytes = fs::read(anchor_path(dir)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn write_anchor(dir: &Path, anchor: &AuditAnchor) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(anchor)
        .map_err(|e| StoreError::State(format!("序列化审计锚点失败: {e}")))?;
    digilegacy_security::backup::write_private_atomic(&anchor_path(dir), &bytes)
        .map_err(StoreError::State)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn temp_dir(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "dgl_anchor_{tag}_{}_{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn anchor_roundtrips_and_missing_file_reads_as_none() {
        let dir = temp_dir("roundtrip");
        assert!(read_anchor(&dir).is_none());
        let anchor = AuditAnchor {
            id: 42,
            hash: "a".repeat(64),
            verified_at: "2026-12-31T09:00:00+08:00".to_string(),
        };
        write_anchor(&dir, &anchor).unwrap();
        assert_eq!(read_anchor(&dir).unwrap(), anchor);
        let raw = fs::read_to_string(anchor_path(&dir)).unwrap();
        assert!(raw.contains("\"id\": 42"));
        assert!(raw.contains("\"verifiedAt\""));
        // A corrupt anchor file must not crash callers: treat it as absent.
        fs::write(anchor_path(&dir), b"{not json").unwrap();
        assert!(read_anchor(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
