//! Declared access works and writes no denial rows.

use crate::caps::tests::{Audit, Fx, URL};
use crate::caps::HttpRequest;

#[test]
fn own_table_reads_and_writes() {
    let fx = Fx::new();
    let audit = Audit(fx.store.clone());
    let ctx = fx.ctx(&audit);
    let sql = "INSERT INTO nocturne_notes_items (body) VALUES (?1)";
    assert_eq!(ctx.execute(sql, &[&"first note"]).unwrap(), 1);
    let rows: Vec<(i64, String)> = ctx
        .all("SELECT id, body FROM nocturne_notes_items", &[])
        .unwrap();
    assert_eq!(rows, vec![(1, "first note".to_string())]);
    assert!(fx.audit_rows().is_empty());
}

#[test]
fn declared_secret_yields_an_opaque_handle() {
    let fx = Fx::new();
    fx.vault
        .put("notes_api_token", b"nocturne-fake-1234")
        .unwrap();
    let audit = Audit(fx.store.clone());
    let h = fx.ctx(&audit).secret("notes_api_token").unwrap();
    assert_eq!(h.name(), "notes_api_token");
    // The handle's Debug is redacted; the bytes are reachable only inside the vault.
    assert!(!format!("{h:?}").contains("1234"));
    assert!(fx.audit_rows().is_empty());
}

#[tokio::test]
async fn listed_host_goes_through_egress_replay() {
    let fx = Fx::new();
    let audit = Audit(fx.store.clone());
    let resp = fx
        .ctx(&audit)
        .http(HttpRequest::get("notes:fetch", URL))
        .await
        .unwrap();
    assert_eq!((resp.status, resp.body.as_slice()), (200, &b"pong"[..]));
    assert!(fx.audit_rows().is_empty());
}

#[test]
fn declared_bucket_round_trips() {
    let fx = Fx::new();
    let audit = Audit(fx.store.clone());
    let ctx = fx.ctx(&audit);
    let b = ctx.bucket("notes").unwrap();
    b.put("drafts/one.txt", b"hello").unwrap();
    assert_eq!(b.get("drafts/one.txt").unwrap(), b"hello");
    assert_eq!(b.head("drafts/one.txt").unwrap(), Some(5));
    assert!(fx.dir.path().join("notes/drafts/one.txt").is_file());
    assert!(fx.audit_rows().is_empty());
}
