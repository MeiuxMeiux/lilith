//! BURN-DOUBLE-A2-07: the crew rules document over `/api/rules`: saved whole, bad rules
//! refused with nothing written, the old values logged.

use serde_json::{json, Value};

#[path = "web_rig/mod.rs"]
mod web_rig;
use web_rig::App;

fn rules(over: Value) -> Value {
    let mut r = json!({"ratio": 6, "junior_weight": 2, "min_adults": 1,
        "tier_adult": "Chaperone", "tier_junior": "Helper",
        "kinds": [{"kind": "background", "label": "Background check"}, {"kind": "cpr", "label": "CPR"}],
        "required": ["background", "cpr"], "roles": ["lead", "crew", "driver"]});
    for (k, v) in over.as_object().unwrap() {
        r[k] = v.clone();
    }
    r
}

#[tokio::test]
async fn rules_save_whole_and_bad_rules_are_refused() {
    let a = App::new();
    let seed = a.1.r.rules().unwrap();
    for (bad, field) in [
        (json!({"ratio": 0}), "ratio"),
        (json!({"min_adults": 0}), "min_adults"),
        (json!({"tier_adult": " "}), "tiers"),
        (
            json!({"kinds": [{"kind": "Bad Kind", "label": "x"}]}),
            "kinds",
        ),
        (
            json!({"kinds": [{"kind": "a", "label": "x"}, {"kind": "a", "label": "y"}]}),
            "kinds",
        ),
        (json!({"required": ["first_aid"]}), "required"),
        (json!({"roles": []}), "roles"),
    ] {
        let (c, v) = a
            .call("PUT", "/api/rules", Some("boss"), rules(bad.clone()))
            .await;
        assert_eq!(
            (c, &v["error"]),
            (422, &json!("invalid")),
            "{bad} ({field})"
        );
        assert_eq!(a.1.r.rules().unwrap(), seed, "{bad}: nothing written");
    }
    let (c, v) = a
        .call("PUT", "/api/rules", Some("boss"), rules(json!({})))
        .await;
    assert_eq!(c, 200, "{v}");
    assert_eq!(v, rules(json!({})));
    let cfg = a.1.r.config().unwrap();
    assert_eq!(
        (cfg.rule.ratio, cfg.rule.min_adults, cfg.tier_adult.as_str()),
        (6, 1, "Chaperone")
    );
    assert_eq!(
        a.call("GET", "/api/rules", Some("eye"), Value::Null)
            .await
            .1,
        v
    );
    let log: Vec<(String, String)> =
        a.1.r_log("SELECT key, value FROM crew_config_log WHERE key = 'ratio'");
    assert_eq!(log, vec![("ratio".into(), "8".into())]);
}
