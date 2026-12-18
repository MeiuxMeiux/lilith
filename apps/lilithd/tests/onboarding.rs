//! DS-64 first-run checklist: steps come from the product's steps.toml in file order, unknown
//! ids and steps of plugins that are off are skipped, `done` ticks from live state, dismiss is
//! per account and needs settings.edit; others see no steps; no file = no steps.

use crate::rig;

use serde_json::Value;

const URL: &str = "/admin/api/onboarding";
const STEPS: &str = r#"
[[steps]]
id = "passkey"
label = "Sign in with a passkey"
panel = "account"
[[steps]]
id = "warp"
label = "Not a check lilith knows"
[[steps]]
id = "flavor"
label = "Pick a flavor"
hint = "Choose the look."
panel = "skins"
[[steps]]
id = "gig"
label = "Add a gig"
panel = "events"
"#;

async fn call(r: &rig::Rig, m: &str, url: &str, who: &rig::Who) -> (u16, Value) {
    let (code, _, text) = r.call(m, url, Some(who), true, None).await;
    (code, serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn write_steps(r: &rig::Rig, text: &str) {
    let dir = r.dir.path().join("site/settings/onboarding");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("steps.toml"), text).unwrap();
}

fn ids(v: &Value) -> Vec<(String, bool)> {
    let rows = v["steps"].as_array().unwrap();
    let row = |s: &Value| {
        (
            s["id"].as_str().unwrap().into(),
            s["done"].as_bool().unwrap(),
        )
    };
    rows.iter().map(row).collect()
}

#[tokio::test]
async fn steps_tick_from_live_state_and_dismiss_is_per_account() {
    let r = rig::rig();
    let owner = r.owner();
    let (code, v) = call(&r, "GET", URL, &owner).await;
    assert_eq!((code, v["dismissed"].as_bool()), (200, Some(false)), "{v}");
    assert!(
        v["steps"].as_array().unwrap().is_empty(),
        "no file = no steps: {v}"
    );

    write_steps(&r, STEPS);
    let (_, v) = call(&r, "GET", URL, &owner).await;
    let want = [("passkey", false), ("flavor", false)].map(|(i, d)| (i.to_string(), d));
    assert_eq!(ids(&v), want, "unknown id and events-off skipped: {v}");
    assert_eq!(v["steps"][1]["hint"], "Choose the look.");
    assert_eq!(v["steps"][1]["panel"], "skins");

    let st = &r.booted.state;
    let seed = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
                VALUES ('lilith.skin', ?1, '{}', 0, ?2)";
    st.store.write(|c| c.execute(seed, (1, "seed"))).unwrap();
    let (_, v) = call(&r, "GET", URL, &owner).await;
    assert_eq!(
        v["steps"][1]["done"], false,
        "a seeded look is not a choice"
    );
    let by = owner.user.to_string();
    st.store
        .write(|c| c.execute(seed, (2, by.as_str())))
        .unwrap();
    if cfg!(feature = "events") {
        st.plugins.enable("events").unwrap();
    }
    let (_, v) = call(&r, "GET", URL, &owner).await;
    let mut want = vec![("passkey".to_string(), false), ("flavor".into(), true)];
    if cfg!(feature = "events") {
        want.push(("gig".into(), false));
    }
    assert_eq!(ids(&v), want, "{v}");

    let ed = r.editor(&owner);
    let (code, v) = call(&r, "GET", URL, &ed).await;
    assert_eq!((code, v["dismissed"].as_bool()), (200, Some(true)), "{v}");
    assert!(v["steps"].as_array().unwrap().is_empty(), "{v}");
    let (code, _) = call(&r, "POST", &format!("{URL}/dismiss"), &ed).await;
    assert_eq!(code, 403);

    let (code, v) = call(&r, "POST", &format!("{URL}/dismiss"), &owner).await;
    assert_eq!((code, v["dismissed"].as_bool()), (200, Some(true)), "{v}");
    let (code, _) = call(&r, "POST", &format!("{URL}/dismiss"), &owner).await;
    assert_eq!(code, 200, "a second dismiss is fine");
    let (_, v) = call(&r, "GET", URL, &owner).await;
    assert_eq!(v["dismissed"], true, "{v}");
    assert_eq!(
        ids(&v).len(),
        want.len(),
        "steps still listed after dismiss"
    );
}

#[tokio::test]
async fn a_broken_steps_file_is_an_error_not_a_guess() {
    let r = rig::rig();
    let owner = r.owner();
    write_steps(
        &r,
        "[[steps]]\nid = \"passkey\"\nlabel = \"x\"\ncolour = \"gold\"\n",
    );
    let (code, v) = call(&r, "GET", URL, &owner).await;
    assert_eq!((code, v["error"].as_str()), (500, Some("internal")), "{v}");
}
