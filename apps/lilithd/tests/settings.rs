//! W1-33: plugin settings routes for the plugin-settings panel: list plugins with an
//! embedded schema, GET {schema, values}, PUT checked against the schema (secrets and
//! unknown keys refused), every save a new revision; plugins.manage + CSRF.
//! SEC1-P12: unflagged secret-looking keys refused, strings capped at 4096 by default.

use crate::rig;

use std::sync::Arc;

use lilith_sdk::Plugin;
use lilithd::{app, ui};
use rig::{parse, rig, Rig};

/// A compiled plugin that only declares (manifest, settings schema).
struct Fixture(&'static str, &'static str);

impl Plugin for Fixture {
    fn manifest(&self) -> &'static str {
        self.0
    }
    fn settings_schema(&self) -> Option<&'static str> {
        Some(self.1)
    }
}

const EVENTS: &str = "id = \"nocturne-events\"\nname = \"Nocturne events\"\nversion = \"0.1.0\"\napi = \"1.0\"\nkind = \"feature\"\nrequires = []\ncapabilities = []\nsettings = \"settings.schema.json\"\n";
const VAULTY: &str = r#"{"type":"object","properties":{"note":{"type":"string"},
    "Api_Token":{"type":"string"},"db_password":{"type":"string","x-lilith-secret":true},
    "hook_secret":{"type":"string","x-lilith-plain":true},"max_tokens":{"type":"integer"}}}"#;
const SMS: &str = include_str!("../../../plugins/sms/settings.schema.json");

/// The rig with extra compiled plugins that declare a settings schema.
fn with_events() -> Rig {
    let mut r = rig();
    let mut list: Vec<Arc<dyn Plugin>> = r.booted.state.compiled.iter().cloned().collect();
    let schema = include_str!("fixtures/settings.schema.json");
    list.push(Arc::new(Fixture(EVENTS, schema)));
    let vaulty = EVENTS.replace("events", "vaulty").leak();
    list.push(Arc::new(Fixture(vaulty, VAULTY)));
    let (sms, id) = (SMS, EVENTS.replace("events", "sms").leak());
    list.push(Arc::new(Fixture(id, sms)));
    r.booted.state.compiled = Arc::new(list);
    let assets = ui::Assets::load(&rig::opts(r.dir.path()).ui_dist).unwrap();
    r.app = app(&r.booted, assets);
    r
}

#[tokio::test]
async fn list_get_and_save_settings_revisions() {
    let r = with_events();
    let o = r.owner();
    let e = r.editor(&o);
    let base = "/admin/api/plugins";
    assert_eq!(
        r.call("GET", &format!("{base}/settings"), Some(&e), false, None)
            .await
            .0,
        403
    );
    let (code, _, body) = r
        .call("GET", &format!("{base}/settings"), Some(&o), false, None)
        .await;
    assert_eq!(code, 200);
    let listed = parse(&body);
    let ours = serde_json::json!({ "id": "nocturne-events", "label": "Nocturne events" });
    assert!(
        listed.as_array().is_some_and(|a| a.contains(&ours)),
        "list holds nocturne-events (default plugins may add their own): {listed}"
    );

    let url = format!("{base}/nocturne-events/settings");
    let (code, _, body) = r.call("GET", &url, Some(&o), false, None).await;
    assert_eq!(code, 200);
    let v = parse(&body);
    assert_eq!(
        (v["schema"]["type"].as_str(), v["values"].clone()),
        (Some("object"), serde_json::json!({}))
    );
    let gone = format!("{base}/roadmap/settings");
    assert_eq!(r.call("GET", &gone, Some(&o), false, None).await.0, 404);

    let good = r#"{"settings":{"venue":"Nocturne Hall","capacity":120,"days":["fri","sat"]}}"#;
    assert_eq!(
        r.call("PUT", &url, Some(&o), false, Some(good)).await.0,
        403,
        "CSRF"
    );
    let (code, _, body) = r.call("PUT", &url, Some(&o), true, Some(good)).await;
    assert_eq!((code, parse(&body)["rev"].as_i64()), (200, Some(1)));
    let secret = r#"{"settings":{"venue":"Nocturne Hall","capacity":120,"ticketing_key":"x"}}"#;
    let (code, _, body) = r.call("PUT", &url, Some(&o), true, Some(secret)).await;
    let v = parse(&body);
    assert_eq!(
        (code, v["error"].as_str(), v["key"].as_str()),
        (400, Some("secret_setting"), Some("ticketing_key"))
    );
    let again = r#"{"settings":{"venue":"Nocturne Annex","capacity":80}}"#;
    let (_, _, body) = r.call("PUT", &url, Some(&o), true, Some(again)).await;
    assert_eq!(parse(&body)["rev"], 2);
    let (_, _, body) = r.call("GET", &url, Some(&o), false, None).await;
    assert_eq!(
        parse(&body)["values"],
        serde_json::json!({ "venue": "Nocturne Annex", "capacity": 80 })
    );
    let st = &r.booted.state;
    let n = st
        .store
        .read(|c| c.one::<(i64,)>("SELECT COUNT(*) FROM plugin_settings_revs", []))
        .unwrap();
    assert_eq!(n.0, 2, "every save is a new row; nothing overwritten");
}

#[tokio::test]
async fn unflagged_secrets_refused_and_strings_capped() {
    let r = with_events();
    let o = r.owner();
    let at = |id: &str, j: serde_json::Value| {
        let (r, o, body) = (&r, &o, serde_json::json!({ "settings": j }).to_string());
        let url = format!("/admin/api/plugins/nocturne-{id}/settings");
        async move {
            let (code, _, b) = r.call("PUT", &url, Some(o), true, Some(&body)).await;
            let v = parse(&b);
            format!("{code} {} {}", v["error"], v["key"])
        }
    };
    let put = |j| at("vaulty", j);
    use serde_json::json;
    let tok = put(json!({ "Api_Token": "x" })).await;
    assert_eq!(tok, r#"400 "unflagged_secret" "Api_Token""#);
    let pw = put(json!({ "db_password": "x" })).await;
    assert_eq!(
        pw, r#"400 "secret_setting" "db_password""#,
        "flagged: vault"
    );
    let long = put(json!({ "note": "n".repeat(4097) })).await;
    assert_eq!(long, r#"400 "bad_value" "note""#, "default cap 4096");
    let n = "n".repeat(4096);
    let ok = put(json!({ "note": n, "hook_secret": "sms/x", "max_tokens": 5 })).await;
    assert_eq!(
        ok, "200 null null",
        "cap inclusive; plain refs, non-strings pass"
    );
    let sms = json!({ "hook_secret": "sms/hook_token", "day_cap": 9 });
    assert_eq!(at("sms", sms).await, "200 null null", "shipped sms schema");
}
