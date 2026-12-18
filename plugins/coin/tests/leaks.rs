//! The token never leaves the vault boundary: across a confirmed repoint, a provider
//! refusal, a provider error and an unlisted host, the runtime-only fake token value is
//! in no response body, audit event, error text or stored row; the plugin source logs
//! nothing (no print or tracing macros), so there is no log line to leak into.

use crate::common;

use axum::http::StatusCode;
use common::fake::{app, call};
use common::{coin, rig, FAKE, HOST};
use lilith_plugin_coin::repoint::repoint;
use lilith_plugin_coin::routes::REPOINT;

#[tokio::test(flavor = "current_thread")]
async fn token_value_appears_nowhere() {
    let r = rig("coin_leaks");
    for (slug, base) in [
        ("ok", format!("https://{HOST}")),
        ("revoked", format!("https://{HOST}/revoked")),
        ("down", format!("https://{HOST}/down")),
        ("unlisted", "https://other.nocturne.example".to_string()),
    ] {
        r.svc.put("owner", &coin(slug, &base)).unwrap();
    }
    let (svc, events, wire) = (r.svc.clone(), r.events.clone(), r.wire);
    let mut seen = Vec::new();
    let e = repoint(
        &svc,
        &r.egress,
        "owner",
        "unlisted",
        "https://nocturne.example/t",
    )
    .await;
    let e = e.expect_err("unlisted host refused");
    seen.push(format!("{e:?} {e}"));
    let app = app(svc.clone(), r.egress);
    let to = r#"{"destination":"https://nocturne.example/tonight"}"#;
    let hdr = [("x-who", "m1"), ("x-perms", REPOINT), ("x-step", "1")];
    for (slug, want) in [
        ("revoked", StatusCode::BAD_GATEWAY),
        ("down", StatusCode::BAD_GATEWAY),
        ("unlisted", StatusCode::BAD_GATEWAY),
        ("ok", StatusCode::OK),
    ] {
        let (c, b) = call(&app, &format!("/admin/coins/{slug}/repoint"), &hdr, to).await;
        assert_eq!(c, want, "{slug}: {b}");
        assert!(
            !b.contains("sign in again"),
            "provider text is not echoed: {b}"
        );
        seen.push(b);
    }
    seen.push(call(&app, "/admin", &hdr, "").await.1);
    seen.push(call(&app, "/show/ok", &[], "").await.1);
    for e in events.lock().unwrap().iter() {
        seen.push(format!("{e:?}"));
    }
    for c in svc.list().unwrap() {
        seen.push(format!("{c:?} {:?}", svc.history(&c.slug).unwrap()));
    }
    for (_, headers, _) in wire.seen.lock().unwrap().iter() {
        seen.push(format!("{headers:?}"));
    }
    assert!(seen.len() > 10);
    for s in &seen {
        assert!(!s.contains(FAKE), "token value leaked: {s}");
    }
}

#[test]
fn plugin_source_logs_nothing() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for f in std::fs::read_dir(dir).unwrap() {
        let p = f.unwrap().path();
        let src = std::fs::read_to_string(&p).unwrap();
        for m in [
            "println!",
            "eprintln!",
            "dbg!",
            "tracing::",
            "log::",
            "info!(",
            "debug!(",
        ] {
            assert!(!src.contains(m), "{} uses {m}", p.display());
        }
    }
}
