//! Share tokens on a hand-advanced clock: hashed at rest, expiry, revoke, input checks.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_echo::share::{hash, ShareError, DEFAULT_TTL_MS, MAX_TTL_MS, TOKEN_BYTES};
use lilith_echo::{EchoPlugin, Shares};
use lilith_sdk::Plugin;
use lilith_store::Store;

const T0: i64 = 1_700_000_000_000;

pub(super) fn rig() -> (Shares, Store, Arc<AtomicI64>) {
    let store = Store::memory("echo-share").unwrap();
    let sql = EchoPlugin::default().migrations()[0].sql;
    let body: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    store
        .write(|c| {
            for s in body.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                c.execute(s, [])?;
            }
            Ok(())
        })
        .unwrap();
    let clock = Arc::new(AtomicI64::new(T0));
    let c = clock.clone();
    (
        Shares::new(store.clone(), Arc::new(move || c.load(Ordering::SeqCst))),
        store,
        clock,
    )
}

#[test]
fn token_is_random_and_stored_only_hashed() {
    let (s, store, _) = rig();
    let a = s.mint("/notes/first", None, "u1").unwrap();
    let b = s.mint("/notes/first", None, "u1").unwrap();
    assert_eq!(a.token.len(), TOKEN_BYTES * 2);
    assert_ne!(a.token, b.token);
    assert_eq!(a.expires_at, T0 + DEFAULT_TTL_MS);
    let rows: Vec<(String,)> = store
        .read(|c| c.all("SELECT token_hash FROM echo_shares", []))
        .unwrap();
    assert!(rows.iter().all(|r| r.0 != a.token && r.0 != b.token));
    assert!(rows.iter().any(|r| r.0 == hash(&a.token)));
}

#[test]
fn resolves_until_expiry() {
    let (s, _, clock) = rig();
    let m = s.mint("/notes/first", Some(60_000), "u1").unwrap();
    assert_eq!(
        s.resolve(&m.token).unwrap().as_deref(),
        Some("/notes/first")
    );
    assert_eq!(
        s.resolve(&m.token.to_ascii_uppercase()).unwrap().as_deref(),
        Some("/notes/first")
    );
    clock.store(T0 + 59_999, Ordering::SeqCst);
    assert!(s.resolve(&m.token).unwrap().is_some());
    clock.store(T0 + 60_000, Ordering::SeqCst);
    assert_eq!(s.resolve(&m.token).unwrap(), None);
}

#[test]
fn revoke_kills_the_token_and_keeps_the_row() {
    let (s, store, _) = rig();
    let m = s.mint("/notes/first", None, "u1").unwrap();
    s.revoke(&m.id, "u1", false).unwrap();
    s.revoke(&m.id, "u1", false).unwrap();
    assert_eq!(s.resolve(&m.token).unwrap(), None);
    let n: (i64,) = store
        .read(|c| c.one("SELECT COUNT(*) FROM echo_shares", []))
        .unwrap();
    assert_eq!(n.0, 1);
    assert_eq!(s.revoke("nope", "u1", true), Err(ShareError::NotFound));
}

#[test]
fn refuses_off_site_targets_bad_ttl_and_junk_tokens() {
    let (s, _, _) = rig();
    for t in [
        "https://elsewhere.example/",
        "//elsewhere.example",
        "notes",
        "/a\\b",
        "/a\nb",
    ] {
        assert!(
            matches!(s.mint(t, None, "u1"), Err(ShareError::Invalid(_))),
            "{t}"
        );
    }
    assert!(s.mint("/x", Some(0), "u1").is_err());
    assert!(s.mint("/x", Some(MAX_TTL_MS + 1), "u1").is_err());
    assert_eq!(s.resolve("short").unwrap(), None);
    assert_eq!(s.resolve(&"z".repeat(TOKEN_BYTES * 2)).unwrap(), None);
}
