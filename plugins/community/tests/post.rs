//! Posting gates (bot check, live member, rate limit), mentions stored as ids, and
//! the public read route (404 when off, unknown or malformed).

mod common;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::{new, rig, say, text, ADA, BO};
use lilith_plugin_community::comments::Limiter;
use lilith_plugin_community::{Community, Error};
use lilith_sdk::Plugin;
use serde_json::json;
use tower::ServiceExt;

#[test]
fn bot_member_and_rate_limit_gate_posting() {
    let (c, clock) = rig("post_gates");
    c.set_comments("docs", true).unwrap();
    let mut bad = new("docs", None, ADA, text("hi"));
    bad.proof = "forged".into();
    assert!(matches!(c.post(&bad), Err(Error::Bot)));
    let r = c.post(&new("docs", None, "member-gone", text("hi")));
    assert!(matches!(r, Err(Error::NotMember)));
    assert!(matches!(
        c.post(&new("docs", None, "", text("hi"))),
        Err(Error::NotMember)
    ));

    let now = Arc::new({
        let k = clock.clone();
        move || k.now()
    });
    let c = c.with_limiter(Limiter::new(2, 60_000, now));
    say(&c, "docs", None, "one");
    say(&c, "docs", None, "two");
    assert!(matches!(
        c.post(&new("docs", None, ADA, text("3"))),
        Err(Error::RateLimited)
    ));
    c.post(&new("docs", None, BO, text("other author")))
        .unwrap();
    clock.advance(60_000);
    say(&c, "docs", None, "next window");
}

#[test]
fn mentions_resolve_to_member_ids() {
    let (c, _) = rig("post_mentions");
    c.set_comments("docs", true).unwrap();
    let body = json!([
        { "text": "thanks @Ada and @bo, cc @nobody, mail night@ada.example" },
        { "text": "@ada again", "marks": ["bold"] },
        { "text": "`@bo` in code", "marks": ["code"] },
    ]);
    c.post(&new("docs", None, ADA, body)).unwrap();
    let only_code = json!([{ "text": "@bo", "marks": ["code"] }]);
    c.post(&new("docs", None, ADA, only_code)).unwrap();
    let t = c.thread("docs").unwrap();
    assert_eq!(
        t.comments[0].mentions,
        vec![ADA.to_string(), BO.to_string()]
    );
    assert!(t.comments[1].mentions.is_empty());
}

fn get(p: &Community, uri: &str) -> (StatusCode, String) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let req = Request::get(uri).body(Body::empty()).unwrap();
        let res = p.routes().unwrap().oneshot(req).await.unwrap();
        let status = res.status();
        let b = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        (status, String::from_utf8(b.to_vec()).unwrap())
    })
}

#[test]
fn read_route_serves_skin_html_and_hides_off_nodes() {
    let (c, _) = rig("post_route");
    c.set_comments("docs", true).unwrap();
    say(&c, "docs", None, "Nocturne <b>hello</b>");
    let p = Community::new(c.clone());
    let (s, html) = get(&p, "/thread/docs");
    assert_eq!(s, StatusCode::OK);
    assert!(html.contains("Nocturne &lt;b&gt;hello"), "{html}");
    assert_eq!(get(&p, "/thread/blog").0, StatusCode::NOT_FOUND);
    assert_eq!(get(&p, "/thread/ghost").0, StatusCode::NOT_FOUND);
    assert_eq!(get(&p, "/thread/..%2Fdocs").0, StatusCode::NOT_FOUND);
    assert_eq!(get(&p, "/ping").0, StatusCode::OK);
}
