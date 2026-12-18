//! W7-02: Dantalion mounts at /p/dantalion behind the kernel gate (signed out 401, no
//! `dantalion.view` 403, writes need CSRF); the archive source fetches through
//! lilith-egress with the `archive_base` setting as its one host (unset = off, nothing
//! sent); fetched items browse. Labels and dumps over the routes: dantalion_labels.rs.
#![cfg(feature = "dantalion")]

use crate::rig;

use std::sync::Arc;

use lilith_egress::replay::save;
use lilith_egress::{Response, ZeroCap};
use lilith_plugin_dantalion::{Archive, Fetch, Watches};
use lilith_store::PluginStore;
use lilithd::wire::dantalion::{tick, EgressFetch, ID};
use rig::{parse, rig, Rig};

const BASE: &str = "https://archive.nocturne.example";
const SINCE: i64 = 1_700_000_000;

fn settings(r: &Rig, json: &str) {
    let q = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
             SELECT ?2, COALESCE(MAX(rev), 0) + 1, ?1, 0, 'nocturne-test'
             FROM plugin_settings_revs WHERE plugin = ?2";
    let store = &r.booted.state.store;
    store
        .write(|c| c.execute(q, [json, ID]).map(|_| ()))
        .unwrap();
}

fn fixture(dir: &std::path::Path, kind: &str, body: &str) {
    let url =
        format!("{BASE}/api/{kind}/search?community=nocturne&after={SINCE}&limit=100&sort=desc");
    let resp = Response {
        status: 200,
        url,
        headers: vec![],
        body: body.as_bytes().to_vec(),
    };
    save(dir, "GET", &resp).unwrap();
}

fn archive(r: &Rig) -> Archive {
    let h = PluginStore::new(r.booted.state.store.clone(), "dantalion_").unwrap();
    Archive::new(h, Arc::new(lilithd::wire::now_ms))
}

#[tokio::test(flavor = "multi_thread")]
async fn mounted_gated_and_fetches_through_egress() {
    let r = rig();
    let owner = r.owner();
    let editor = r.editor(&owner);
    r.booted.state.plugins.enable("dantalion").unwrap();
    assert_eq!(
        r.call("GET", "/p/dantalion", None, false, None).await.0,
        401
    );
    assert_eq!(
        r.call("GET", "/p/dantalion", Some(&editor), false, None)
            .await
            .0,
        403
    );

    let store = r.booted.state.store.clone();
    let dir = tempfile::tempdir().unwrap();
    let fetch: Arc<dyn Fetch> = Arc::new(EgressFetch::new(
        store.clone(),
        Arc::new(ZeroCap),
        Some(dir.path().into()),
    ));
    let off = fetch
        .get("/api/posts/search?community=nocturne")
        .unwrap_err();
    assert!(off.contains("archive off"), "{off}");

    settings(
        &r,
        &format!(r#"{{"archive_base": "{BASE}", "page_limit": 100, "gap_ms": 250}}"#),
    );
    let posts = r#"{"data": [
      {"id": "p1", "title": "Lantern review", "selftext": "the lantern is great", "author": "LanternKeeper", "created_utc": 1700000500},
      {"id": "p2", "title": "Lantern again", "selftext": "lantern broken, avoid", "author": "MothFan", "created_utc": 1700000400}]}"#;
    fixture(dir.path(), "posts", posts);
    fixture(dir.path(), "comments", "[]");
    let a = archive(&r);
    Watches(a.clone())
        .add("nocturne", SINCE, "archive", "test")
        .unwrap();
    let (a2, s2) = (a.clone(), store.clone());
    let ran = tokio::task::spawn_blocking(move || tick(&a2, fetch, &s2))
        .await
        .unwrap()
        .unwrap();
    assert!(ran >= 2, "posts and comments pages ran: {ran}");
    assert_eq!(a.count(Some("nocturne")).unwrap(), 2);

    let (code, _, text) = r
        .call("GET", "/p/dantalion/c/nocturne", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200, "{text}");
    assert_eq!(parse(&text)["threads"].as_array().unwrap().len(), 2);
    assert!(!text.contains("LanternKeeper"), "authors are hashes only");
}
