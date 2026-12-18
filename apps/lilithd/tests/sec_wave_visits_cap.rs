//! OH-34 (visits): one client reloading one page all day moves that page's views at most
//! `uniques::VIEW_CAP` times; another client still counts. The cap lives in the
//! worker's memory under the day's salt, like the uniques set: nothing is written.
#![cfg(all(feature = "visits", feature = "content"))]

use crate::rig;

use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use rig::{parse, Rig, Who};

async fn hit(r: &Rig, browser: &str) {
    let ua = format!("Mozilla/5.0 (X11; Linux x86_64) {browser}");
    let req = Request::get("/no-such-page")
        .header("accept", "text/html")
        .header("accept-language", "en-US,en;q=0.9")
        .header("user-agent", ua)
        .body(Body::empty())
        .unwrap();
    r.send(req).await;
}

async fn total(r: &Rig, who: &Who, want: i64) -> serde_json::Value {
    for _ in 0..150 {
        let url = "/p/visits/api/summary";
        let (_, _, t) = r.call("GET", url, Some(who), false, None).await;
        let s = parse(&t);
        if s["total"].as_i64() == Some(want) {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("total never reached {want}");
}

#[tokio::test]
async fn one_client_cannot_inflate_a_pages_views() {
    let r = rig::rig();
    r.booted.state.plugins.enable("content").unwrap();
    r.booted.state.plugins.enable("visits").unwrap();
    let owner = r.owner();
    let cap = lilith_plugin_visits::uniques::VIEW_CAP as i64;
    for _ in 0..cap * 3 {
        hit(&r, "Firefox/140.0").await;
    }
    // The worker is FIFO: once the other client's view lands, every flood hit is settled.
    hit(&r, "Chrome/141.0").await;
    let s = total(&r, &owner, cap + 1).await;
    assert_eq!(s["uniques"].as_i64(), Some(2), "{s}");
}
