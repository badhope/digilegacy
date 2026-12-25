//! DOM-07 family drill commands: record a family-perspective dry run and read
//! its history. A drill is an observation about the deliverables, never a
//! change to assets, heirs, triggers or credentials.

use serde_json::{json, Value};

use digilegacy_domains::drill;
use digilegacy_foundation::PlatformError;

use crate::{map_domain, parse, Application};

impl Application {
    pub fn drills_list(&self, _args: Value) -> Result<Value, PlatformError> {
        let page = drill::list(self.store()).map_err(map_domain)?;
        Ok(json!(page))
    }

    pub fn drills_record(&self, args: Value) -> Result<Value, PlatformError> {
        let input: drill::RecordInput = parse(args)?;
        let run = drill::record(self.store(), input).map_err(map_domain)?;
        self.audit(
            "drill.record",
            &format!(
                "id={};result={};blockers={};scenario={}",
                run.id, run.result, run.blocker_count, run.scenario
            ),
        )?;
        Ok(json!(run))
    }
}
