//! Disable means inert (no routes, jobs, events or migrations) and never deletes data.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::Guestbook;
use lilith_kernel::http::{with_layers, HttpOptions};
use lilith_sdk::{Event, Registry};
use lilith_store::migrate;
use tower::ServiceExt;

const ID: &str = "nocturne-guestbook";

async fn status(r: &Registry, path: &str) -> StatusCode {
    let opts = HttpOptions {
        slug: "nocturne".into(),
        body_limit: 1024,
        upload_limit: 1024,
        assets_dir: None,
    };
    let req = Request::get(path).body(Body::empty()).unwrap();
    with_layers(r.router(), &opts)
        .oneshot(req)
        .await
        .unwrap()
        .status()
}

fn rows(db: &std::path::Path) -> i64 {
    let c = rusqlite::Connection::open(db).unwrap();
    c.query_row("SELECT count(*) FROM nocturne_guestbook_entries", [], |r| {
        r.get(0)
    })
    .unwrap()
}

#[tokio::test]
async fn disable_is_inert_and_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    let mut r = Registry::new();
    r.register(Box::new(Guestbook::default())).unwrap();
    assert!(
        r.migrations().unwrap().is_empty(),
        "disabled: no migrations"
    );

    r.enable(ID).unwrap();
    migrate::run(&db, &r.migrations().unwrap()).unwrap();
    let c = rusqlite::Connection::open(&db).unwrap();
    c.execute(
        "INSERT INTO nocturne_guestbook_entries (body) VALUES ('first light')",
        [],
    )
    .unwrap();
    drop(c);
    assert_eq!(
        status(&r, "/p/nocturne-guestbook/hello").await,
        StatusCode::OK
    );
    assert_eq!(r.jobs().len(), 1);
    assert_eq!(r.jobs()[0].kind, "nocturne-guestbook.digest");
    assert!((r.jobs()[0].run)("{}").is_ok());
    assert_eq!(r.events().len(), 1);
    (r.events()[0].handle)(&Event {
        topic: "user.created".into(),
        payload: "{}".into(),
    });

    r.disable(ID).unwrap();
    assert_eq!(
        status(&r, "/p/nocturne-guestbook/hello").await,
        StatusCode::NOT_FOUND
    );
    assert!(r.jobs().is_empty() && r.events().is_empty());
    assert!(r.migrations().unwrap().is_empty());
    assert!(r.panels().is_empty() && r.blocks().is_empty());
    assert!(r.mcp_tools().is_empty() && r.cli().is_empty());
    assert_eq!(rows(&db), 1, "disable never deletes");

    r.enable(ID).unwrap();
    migrate::run(&db, &r.migrations().unwrap()).unwrap();
    assert_eq!(rows(&db), 1, "re-enable keeps data");
    assert_eq!(
        status(&r, "/p/nocturne-guestbook/hello").await,
        StatusCode::OK
    );
}
