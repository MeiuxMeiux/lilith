//! SEC1-HEAVY-BLOCKING (U4/U14/P6): pack install, font upload and plugin switches run on
//! the blocking pool behind one in-flight budget. Past it: 503 `busy` + Retry-After and
//! nothing written; the permit comes back after success, failure and a panic.
//! The budget hangs on the app's state, so other test apps never share it.

mod fonts_form;
use crate::rig;

use axum::body::Body;
use axum::http::Request;
use fonts_form::{form, post, woff2};
use lilithd::heavy::{BUDGET, RETRY_AFTER};
use rig::{parse, rig, Rig, Who};

const PACK: &[u8] =
    include_bytes!("../../../crates/lilith-kernel/tests/fixtures/nocturne-skin.zip");

async fn pack(r: &Rig, w: &Who, bytes: &[u8]) -> (u16, Option<String>, String) {
    let req = Request::post("/admin/api/packs")
        .header("cookie", w.cookie())
        .header("x-csrf-token", &w.issued.csrf)
        .header("content-type", "application/zip")
        .body(Body::from(bytes.to_vec()))
        .unwrap();
    let (code, res, body) = r.send(req).await;
    let wait = res
        .headers()
        .get("retry-after")
        .map(|v| v.to_str().unwrap().to_string());
    (code, wait, body)
}

#[tokio::test]
async fn past_the_budget_is_503_and_permits_always_return() {
    let r = rig();
    let o = r.owner();
    let s = r.step_up(&o);
    let font = form(
        "Nocturne Sans",
        "SIL OFL 1.1, see the font's licence.",
        &woff2(),
    );
    let plugin = "/admin/api/plugins/content";
    let heavy = &r.booted.state.heavy;

    let held: Vec<_> = (0..BUDGET).map(|_| heavy.try_permit().unwrap()).collect();
    assert!(heavy.try_permit().is_none(), "budget is {BUDGET}");
    let (code, wait, body) = pack(&r, &s, PACK).await;
    assert_eq!((code, wait.as_deref()), (503, Some(RETRY_AFTER)), "{body}");
    assert_eq!(parse(&body)["error"], "busy");
    let (code, body) = post(&r, &s, true, font.clone()).await;
    assert_eq!((code, parse(&body)["error"].as_str()), (503, Some("busy")));
    let off = Some(r#"{"enabled":false}"#);
    assert_eq!(r.call("PUT", plugin, Some(&s), true, off).await.0, 503);
    let data = r.dir.path().join("data");
    assert!(!data.join("fonts").exists(), "busy: no font written");
    assert!(!data.join("packs").exists(), "busy: no pack written");
    drop(held);
    assert_eq!(heavy.in_flight(), 0);

    // Success releases the permit.
    let (code, _, body) = pack(&r, &s, PACK).await;
    assert_eq!(code, 200, "{body}");
    assert!(parse(&body)["installed"].is_object(), "{body}");
    assert_eq!(post(&r, &s, true, font).await.0, 200);
    let (code, _, body) = r.call("PUT", plugin, Some(&s), true, off).await;
    assert_eq!(
        (code, parse(&body)["enabled"].as_bool()),
        (200, Some(false))
    );
    let on = Some(r#"{"enabled":true}"#);
    assert_eq!(r.call("PUT", plugin, Some(&s), true, on).await.0, 200);
    assert_eq!(heavy.in_flight(), 0, "after success");

    // Failure releases it too.
    let (code, _, body) = pack(&r, &s, b"not a zip").await;
    assert_eq!(
        (code, parse(&body)["rejected"]["reason"].as_str()),
        (200, Some("zip"))
    );
    let junk = form("Nocturne Sans", "OFL", b"GIF89a not a font");
    assert_eq!(post(&r, &s, true, junk).await.0, 415);
    assert_eq!(heavy.in_flight(), 0, "after failure");

    // A panicking job answers 500 and still gives its permit back.
    let res = heavy.run(|| -> u8 { panic!("job blew up") }).await;
    assert_eq!(res.err().map(|r| r.status().as_u16()), Some(500));
    assert_eq!(heavy.in_flight(), 0, "after a panic");
    let ok = heavy.run(|| 7u8).await.ok();
    assert_eq!(ok, Some(7));
}
