//! BETA-PL-01 (SECURITY-REVIEW-1 P2): enable/disable and settings saves land hash-chained
//! audit rows in the write's own transaction: actor, id, version, outcome (a hook refusal
//! is a `refused` row); settings rows name changed keys, never values; a failed audit
//! append leaves no row and no change; the chain verifies.

mod plugins_audit_kit;
use crate::rig;

use plugins_audit_kit::{break_audit, enabled, intact, rig_with, rows};
use serde_json::json;

const API: &str = "/admin/api/plugins";

async fn put(r: &rig::Rig, w: &rig::Who, id: &str, on: bool) -> u16 {
    let body = json!({ "enabled": on }).to_string();
    let url = format!("{API}/{id}");
    r.call("PUT", &url, Some(w), true, Some(&body)).await.0
}

#[tokio::test]
async fn enable_and_disable_each_land_one_row() {
    let r = rig_with();
    let o = r.step_up(&r.owner());
    assert_eq!(put(&r, &o, "nocturne-plain", true).await, 200);
    assert_eq!(put(&r, &o, "nocturne-plain", false).await, 200);
    let me = o.user.to_string();
    let ok = json!({ "version": "0.2.0", "outcome": "ok" });
    let want = [
        (
            me.clone(),
            "plugin.enable".into(),
            "nocturne-plain".into(),
            ok.clone(),
        ),
        (me, "plugin.disable".into(), "nocturne-plain".into(), ok),
    ];
    assert_eq!(rows(&r), want);
    intact(&r);
}

#[tokio::test]
async fn hook_refusal_is_a_refused_row() {
    let r = rig_with();
    let o = r.step_up(&r.owner());
    assert_eq!(put(&r, &o, "nocturne-refuser", true).await, 422);
    assert!(!enabled(&r, "nocturne-refuser"));
    let got = rows(&r);
    let outcomes: Vec<_> = got
        .iter()
        .map(|g| (g.1.as_str(), g.3["outcome"].clone()))
        .collect();
    assert_eq!(
        outcomes,
        [("plugin.enable", json!("refused"))],
        "hook runs before the switch: one refused row, never an ok (SEC1-P5): {got:?}"
    );
    assert_eq!(
        got[0].3,
        json!({ "version": "0.3.0", "outcome": "refused" })
    );
    assert!(
        !got[0].3.to_string().contains("Nocturne refuses"),
        "no hook text"
    );
    intact(&r);
}

#[tokio::test]
async fn refusals_before_the_switch_write_no_row() {
    let r = rig_with();
    let o = r.owner();
    let e = r.editor(&o);
    assert_eq!(put(&r, &e, "nocturne-plain", true).await, 403);
    assert_eq!(put(&r, &o, "nocturne-plain", true).await, 401, "no step-up");
    let o = r.step_up(&o);
    assert_eq!(put(&r, &o, "nocturne-child", true).await, 409);
    assert!(rows(&r).is_empty(), "{:?}", rows(&r));
    intact(&r);
}

#[tokio::test]
async fn failed_audit_rolls_the_switch_back() {
    let r = rig_with();
    let o = r.step_up(&r.owner());
    break_audit(&r, "plugin.enable", "nocturne-plain");
    assert_eq!(put(&r, &o, "nocturne-plain", true).await, 500);
    assert!(
        !enabled(&r, "nocturne-plain"),
        "switch rolled back with its row"
    );
    assert!(rows(&r).is_empty());
    intact(&r);
}

async fn save(r: &rig::Rig, w: &rig::Who, settings: serde_json::Value) -> u16 {
    let url = format!("{API}/nocturne-events/settings");
    let body = json!({ "settings": settings }).to_string();
    r.call("PUT", &url, Some(w), true, Some(&body)).await.0
}

#[tokio::test]
async fn settings_rows_name_changed_keys_never_values() {
    let r = rig_with();
    let o = r.owner();
    let first = json!({ "venue": "Moonlit Room", "capacity": 120, "mail": { "hours_before": 12 } });
    assert_eq!(save(&r, &o, first).await, 200);
    let second = json!({ "venue": "Moonlit Room", "capacity": 140, "mail": { "hours_before": 6 } });
    assert_eq!(save(&r, &o, second).await, 200);
    let got = rows(&r);
    assert_eq!(got.len(), 2, "{got:?}");
    let me = o.user.to_string();
    for (actor, action, target, _) in &got {
        assert_eq!(
            (actor, action.as_str(), target.as_str()),
            (&me, "plugin.settings", "nocturne-events")
        );
    }
    let keys = got[0].3["keys"].as_array().unwrap();
    for k in ["venue", "capacity", "mail.hours_before"] {
        assert!(keys.contains(&json!(k)), "{k} in first save keys: {keys:?}");
    }
    assert_eq!(
        got[1].3,
        json!({ "rev": 2, "keys": ["capacity", "mail.hours_before"] })
    );
    let all = format!("{got:?}");
    for v in ["Moonlit", "120", "140", "\"12\"", ":12", ":6"] {
        assert!(!all.contains(v), "value {v} leaked: {all}");
    }
    intact(&r);
}

#[tokio::test]
async fn failed_settings_audit_saves_nothing() {
    let r = rig_with();
    let o = r.owner();
    break_audit(&r, "plugin.settings", "nocturne-events");
    assert_eq!(
        save(&r, &o, json!({ "venue": "Moonlit Room", "capacity": 9 })).await,
        500
    );
    let q = "SELECT COUNT(*) FROM plugin_settings_revs";
    let (n,): (i64,) = r.booted.state.store.read(|c| c.one(q, [])).unwrap();
    assert_eq!(n, 0, "the revision rolled back with its row");
    assert!(rows(&r).is_empty());
    intact(&r);
}
