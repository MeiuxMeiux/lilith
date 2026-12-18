//! BETA-REL-01a: the served bytes are exactly the ones published (DB wins over files);
//! rollback appends a pointer to an EARLIER publish (twice walks further back, never
//! forward); every change is kept and audited.

mod releases_fx;
use crate::rig;

use releases_fx::*;
use rig::{parse, rig};

#[tokio::test]
async fn db_release_is_served_byte_exact_and_rolls_back() {
    let r = rig();
    keys(&r, PUB);
    let owner = r.owner();
    let up = r.step_up(&owner);
    let on = Some(r#"{"rollout":true}"#);
    assert_eq!(
        r.call("PUT", "/admin/api/downloads", Some(&up), true, on)
            .await
            .0,
        200
    );
    // A stale file on disk loses to the database once a release is published.
    let dir = r.booted.state.data.join("downloads/stable");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), manifest("v0.9.0")).unwrap();
    assert_eq!(
        served(&r).await,
        manifest("v0.9.0"),
        "file until a DB release"
    );
    for v in ["v1.0.0", "v1.1.0", "v1.2.0"] {
        let b = body(v);
        assert_eq!(r.call("POST", URL, Some(&up), true, Some(&b)).await.0, 200);
    }
    assert_eq!(served(&r).await, manifest("v1.2.0"));
    let (_, _, got) = r
        .call(
            "GET",
            "/downloads/stable/manifest.json.sig",
            None,
            false,
            None,
        )
        .await;
    assert_eq!(got, format!("{}\n", sig("v1.2.0")));
    let (_, _, html) = r.call("GET", "/downloads", None, false, None).await;
    assert!(html.contains("v1.2.0 on stable"), "{html}");
    let back = format!("{URL}/rollback");
    let (code, _, b) = r.call("POST", &back, Some(&up), true, Some("{}")).await;
    assert_eq!(code, 200, "{b}");
    assert_eq!(served(&r).await, manifest("v1.1.0"));
    let (code, _, _) = r
        .call("POST", &back, Some(&up), true, Some(r#"{"to":3}"#))
        .await;
    assert_eq!(
        code, 409,
        "never forward: a newer publish is not a rollback target"
    );
    let (code, _, _) = r
        .call("POST", &back, Some(&up), true, Some(r#"{"to":1}"#))
        .await;
    assert_eq!(code, 200, "explicit earlier target");
    assert_eq!(served(&r).await, manifest("v1.0.0"));
    let (code, _, _) = r.call("POST", &back, Some(&up), true, Some("{}")).await;
    assert_eq!(code, 409, "nothing older than the first publish");
    let (_, _, h) = r.call("GET", URL, Some(&up), false, None).await;
    let revs = parse(&h)["revs"].as_array().unwrap().clone();
    assert_eq!(
        revs.len(),
        5,
        "append-only: 3 publishes + 2 rollback pointers kept"
    );
    assert_eq!(
        (revs[0]["of"].as_i64(), revs[0]["rollback"].as_bool()),
        (Some(1), Some(true))
    );
    assert_eq!(revs[0]["version"], "v1.0.0");
    assert!(
        !h.contains("\"manifest\""),
        "history names sha256, not the bytes"
    );
    let pointer: (String,) = r
        .booted
        .state
        .store
        .read(|c| c.one("SELECT json FROM plugin_settings_revs WHERE plugin = 'core.releases.stable' AND rev = 5", []))
        .unwrap();
    assert!(
        !pointer.0.contains("manifest"),
        "a rollback stores a pointer only: {}",
        pointer.0
    );
    let st = &r.booted.state;
    let q = "SELECT COUNT(*) FROM audit_log WHERE action IN ('downloads.publish', 'downloads.rollback')";
    let (n,): (i64,) = st.store.read(|c| c.one(q, [])).unwrap();
    assert_eq!(n, 5);
}
