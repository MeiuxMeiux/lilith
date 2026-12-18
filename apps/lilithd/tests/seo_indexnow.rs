//! W4-05 IndexNow: OFF until the owner sets `site.indexnow = true` (no request sent).
//! The key is a plain `site` setting (public by protocol, never the vault): 32 random hex
//! made on first need, served at `/{key}.txt`, rotatable (the old file stops answering).
//! Pings go through lilith-egress under its capability, replayed from a fixture.
#![cfg(feature = "content")]

use crate::rig;

use std::sync::Arc;

use lilith_egress::replay::save;
use lilith_egress::{Egress, Response, ZeroCap};
use lilithd::site::indexnow::{ensure_key, key_ok, ping, registry, rotate_key, Ping, ENDPOINT};

const BASE: &str = "https://nocturne.example";

fn egress(dir: &std::path::Path) -> Egress {
    Egress::replay(registry(), Arc::new(ZeroCap), dir.to_path_buf())
}

async fn file(r: &rig::Rig, path: &str) -> (u16, String) {
    let (code, _, body) = r.call("GET", path, None, false, None).await;
    (code, body)
}

fn settings(r: &rig::Rig, json: &str) {
    let q = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
             SELECT 'site', COALESCE(MAX(rev), 0) + 1, ?1, 0, 'nocturne-test'
             FROM plugin_settings_revs WHERE plugin = 'site'";
    let store = &r.booted.state.store;
    store.write(|c| c.execute(q, [json]).map(|_| ())).unwrap();
}

#[tokio::test]
async fn off_by_default_sends_nothing_and_has_no_key() {
    let r = rig::rig();
    let empty = tempfile::tempdir().unwrap(); // no fixture: any request would fail
    let urls = vec![format!("{BASE}/pricing")];
    let store = &r.booted.state.store;
    let got = ping(store, &egress(empty.path()), BASE, &urls).await;
    assert_eq!(got, Ok(Ping::Off));
    assert_eq!(file(&r, "/0123456789abcdef.txt").await.0, 404);
}

#[tokio::test]
async fn key_is_generated_once_served_and_rotatable() {
    let r = rig::rig();
    let store = &r.booted.state.store;
    let k = ensure_key(store).unwrap();
    assert!(key_ok(&k) && k.len() == 32 && k.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(ensure_key(store).unwrap(), k, "stable once set");
    assert_eq!(file(&r, &format!("/{k}.txt")).await, (200, k.clone()));
    assert_eq!(
        file(&r, "/robots.txt").await.0,
        200,
        "other files unaffected"
    );
    let k2 = rotate_key(store).unwrap();
    assert_ne!(k2, k);
    assert_eq!(file(&r, &format!("/{k}.txt")).await.0, 404, "old key gone");
    assert_eq!(file(&r, &format!("/{k2}.txt")).await, (200, k2));
}

#[tokio::test]
async fn on_pings_through_egress_with_only_this_sites_urls() {
    let r = rig::rig();
    settings(
        &r,
        r#"{"indexnow":true,"security_contact":"mailto:s@nocturne.example"}"#,
    );
    let dir = tempfile::tempdir().unwrap();
    let recorded = Response {
        status: 202,
        url: ENDPOINT.into(),
        headers: vec![("content-type".into(), "text/plain".into())],
        body: Vec::new(),
    };
    save(dir.path(), "POST", &recorded).unwrap();
    let (eg, store) = (egress(dir.path()), &r.booted.state.store);
    let urls = vec![
        format!("{BASE}/pricing"),
        "https://elsewhere.example/x".into(),
    ];
    assert_eq!(ping(store, &eg, BASE, &urls).await, Ok(Ping::Sent(202)));
    let k = ensure_key(store).unwrap();
    assert_eq!(
        file(&r, &format!("/{k}.txt")).await.1,
        k,
        "key made by the ping"
    );
    let (_, sec) = file(&r, "/.well-known/security.txt").await;
    assert!(
        sec.contains("mailto:s@nocturne.example"),
        "other settings kept: {sec}"
    );
    let off_site = vec!["https://elsewhere.example/x".to_string()];
    let got = ping(store, &eg, BASE, &off_site).await;
    assert_eq!(got, Ok(Ping::Nothing), "only this site's URLs are reported");
}

#[test]
fn the_capability_allows_only_the_indexnow_host() {
    let reg = registry();
    let cap = reg.get(lilithd::site::indexnow::CAP).unwrap();
    assert!(cap.allows("api.indexnow.org", 443, false));
    assert!(!cap.allows("elsewhere.example", 443, false));
    assert!(cap.cost_cents.is_none(), "free: never ledgered as paid");
}
