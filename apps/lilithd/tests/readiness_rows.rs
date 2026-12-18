//! DD-14 readiness, continued: a check that panics counts red; product to-do rows from
//! `site/settings/readiness.toml` read a plugin setting flag. Ids are unique per test.

mod readiness_fx;
use crate::rig;

use readiness_fx::{call, mount};

#[tokio::test]
async fn a_panicking_check_counts_red() {
    let mut r = rig::rig();
    mount(&mut r);
    let owner = r.owner();
    r.booted
        .state
        .readiness
        .check("t3.boom", "Explodes", "", |_| panic!("check bug"));
    r.booted
        .state
        .readiness
        .switch("t3.enabled", "Guarded", &["t3.boom"]);
    let (code, v) = call(
        &r,
        "PUT",
        "/admin/api/switches/t3.enabled",
        &owner,
        Some(r#"{"on":true}"#),
    )
    .await;
    assert_eq!(
        (code, v["red"].clone()),
        (409, serde_json::json!(["t3.boom"])),
        "{v}"
    );
    let (_, v) = call(&r, "GET", "/admin/api/readiness", &owner, None).await;
    let c = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "t3.boom")
        .unwrap();
    assert_eq!(
        (c["ok"].as_bool(), c["reason"].as_str()),
        (Some(false), Some("The check failed to run."))
    );
}

#[tokio::test]
async fn product_rows_read_a_settings_flag() {
    let mut r = rig::rig();
    mount(&mut r);
    let owner = r.owner();
    let dir = r.dir.path().join("site/settings");
    std::fs::create_dir_all(&dir).unwrap();
    let rows = "[[checks]]\nid = \"t4.stop\"\nlabel = \"Confirm the stop\"\nsetting = \"t4plug.stop.ok\"\n\
                [[switches]]\nkey = \"t4.enabled\"\nlabel = \"Open\"\nneeds = [\"t4.stop\"]\n";
    std::fs::write(dir.join("readiness.toml"), rows).unwrap();
    let url = "/admin/api/switches/t4.enabled";
    let (code, _) = call(&r, "PUT", url, &owner, Some(r#"{"on":true}"#)).await;
    assert_eq!(code, 409, "flag unset = red");
    let seed = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
                VALUES ('t4plug', 1, '{\"stop\":{\"ok\":true}}', 0, 'seed')";
    r.booted.state.store.write(|c| c.execute(seed, ())).unwrap();
    let (code, v) = call(&r, "PUT", url, &owner, Some(r#"{"on":true}"#)).await;
    assert_eq!(code, 200, "{v}");
}
