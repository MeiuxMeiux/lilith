//! DS-48: an editor downloads a PNG poster of an event at each size (pixels fixed by
//! the size), anonymous callers and unknown sizes are refused, and an edit re-renders.
#![cfg(feature = "events")]

use crate::rig;

use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use rig::{rig, Rig, Who};
use serde_json::{json, Value};
use tower::ServiceExt;

async fn png(r: &Rig, who: Option<&Who>, url: &str) -> (u16, String, Vec<u8>) {
    let mut b = Request::get(url);
    if let Some(w) = who {
        b = b.header("cookie", w.cookie());
    }
    let res = r
        .app
        .clone()
        .oneshot(b.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let code = res.status().as_u16();
    let ct = res
        .headers()
        .get("content-type")
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();
    (code, ct.unwrap_or_default(), bytes)
}

fn dims(p: &[u8]) -> (u32, u32) {
    assert_eq!(&p[..8], b"\x89PNG\r\n\x1a\n");
    let n = |i: usize| u32::from_be_bytes(p[i..i + 4].try_into().unwrap());
    (n(16), n(20))
}

#[tokio::test]
async fn editor_downloads_a_poster_per_size() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/events";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let ed = r.editor(&owner);
    let mut ev = json!({"title": "Nocturne Late Session", "kind": "gig",
        "starts_at": 1_800_000_000_000_i64, "tz": "Europe/Berlin", "city": "Nocturne City",
        "ticket_url": "https://tickets.example/n", "notes_private": "door code 4411"});
    let base = "/p/events/admin/events";
    let (code, _, body) = r
        .call("POST", base, Some(&ed), true, Some(&ev.to_string()))
        .await;
    assert_eq!(code, 200, "{body}");
    let id = serde_json::from_str::<Value>(&body).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    for (size, px) in [
        ("feed", (1080, 1350)),
        ("story", (1080, 1920)),
        ("a4", (1240, 1754)),
    ] {
        let (code, ct, bytes) = png(&r, Some(&ed), &format!("{base}/{id}/poster/{size}.png")).await;
        assert_eq!((code, ct.as_str()), (200, "image/png"), "{size}");
        assert_eq!(dims(&bytes), px, "{size}");
    }
    let feed = format!("{base}/{id}/poster/feed.png");
    let before = png(&r, Some(&ed), &feed).await.2;
    assert_ne!(png(&r, None, &feed).await.0, 200, "anonymous: refused");
    assert_eq!(
        png(&r, Some(&ed), &format!("{base}/{id}/poster/huge.png"))
            .await
            .0,
        404
    );

    ev["title"] = json!("Nocturne Encore");
    let put = format!("{base}/{id}");
    assert_eq!(
        r.call("POST", &put, Some(&ed), true, Some(&ev.to_string()))
            .await
            .0,
        200
    );
    let after = png(&r, Some(&ed), &feed).await.2;
    assert_ne!(before, after, "an edit re-renders");
}
