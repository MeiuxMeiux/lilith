//! No column anywhere holds an IP (or any peer detail), and the public routes answer:
//! `GET /schema` shows exactly what may be sent; ingest and forget take JSON only.

use crate::common;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use lilith_plugin_telemetry::{Schema, TelemetryPlugin};
use lilith_sdk::Plugin;
use tower::ServiceExt;

const PEER_WORDS: &[&str] = &[
    "ip", "addr", "remote", "forward", "agent", "host", "peer", "geo",
];

#[test]
fn no_column_holds_an_ip() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("../migrations/0001_init.sql"))
        .unwrap();
    let mut tables = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
        .unwrap();
    let names: Vec<String> = tables
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(names.len(), 3);
    for t in &names {
        assert!(t.starts_with("telemetry_"));
        let mut cols = db
            .prepare("SELECT name, type FROM pragma_table_info(?1)")
            .unwrap();
        let cols: Vec<(String, String)> = cols
            .query_map([t], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for (c, _) in &cols {
            let parts: Vec<&str> = c.split('_').collect();
            for w in PEER_WORDS {
                assert!(
                    !parts.iter().any(|p| p.starts_with(w)),
                    "{t}.{c} looks like a peer column"
                );
            }
        }
    }
}

async fn call(r: &axum::Router, req: Request<Body>) -> (StatusCode, String) {
    let res = r.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let body = to_bytes(res.into_body(), 1 << 20).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

fn post(path: &str, body: String) -> Request<Body> {
    Request::post(path)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap()
}

#[test]
fn routes_schema_ingest_forget() {
    let (t, s, _) = common::telemetry("privacy_routes");
    let r = TelemetryPlugin::new(t).routes().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let (st, body) = call(&r, Request::get("/schema").body(Body::empty()).unwrap()).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(Schema::parse(&body).unwrap(), Schema::builtin());
        let b = format!(
            r#"{{"install_id":"{}","events":[{{"name":"settings.theme","props":{{"theme":"dark"}}}},{{"name":"nope"}}]}}"#,
            common::NOCTURNE_A
        );
        let (st, body) = call(&r, post("/ingest", b)).await;
        assert_eq!((st, body.as_str()), (StatusCode::OK, r#"{"accepted":1,"rejected":1}"#));
        let (st, _) = call(&r, post("/ingest", r#"{"install_id":"x","events":[]}"#.into())).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
        let (st, _) = call(&r, post("/ingest", "x".repeat(40 * 1024))).await;
        assert_eq!(st, StatusCode::PAYLOAD_TOO_LARGE);
        let f = format!(r#"{{"install_id":"{}"}}"#, common::NOCTURNE_A);
        let (st, body) = call(&r, post("/forget", f)).await;
        assert_eq!((st, body.as_str()), (StatusCode::OK, r#"{"removed":1}"#));
    });
    assert!(common::rows(&s).is_empty());
}
