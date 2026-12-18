//! BK-10 matrix kit: switch the live booking setup on a booted daemon and read back
//! the rules it reports.
#![allow(dead_code)]

use super::{intake_kit, rig};
use lilith_plugin_intake::engine::preset::resolve;
use lilith_plugin_intake::engine::rules::Rules;
use serde_json::json;

const SETUP: &str = "/p/intake/admin/booking/setup";

/// Switch the live setup through `path` (each a listed alternative) and return the
/// rules lilithd reports for the last one.
pub async fn setup(path: &[&str]) -> Rules {
    let (r, owner) = intake_kit::rig();
    let mut cur = json!(null);
    for to in path {
        let b = json!({ "to": to }).to_string();
        let (c, _, t) = r.call("POST", SETUP, Some(&owner), true, Some(&b)).await;
        let v = rig::parse(&t);
        assert_eq!((c, v["current"]["id"].as_str()), (200, Some(*to)), "{t}");
        cur = v["current"]["rules"].clone();
    }
    serde_json::from_value(cur).expect("rules")
}

pub fn rental_days() -> Rules {
    resolve("preset = \"rental-days\"").unwrap().rules
}
