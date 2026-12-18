//! W7-05g the no-JS report page on the booted app: a browser GET is a full site page
//! (fresh bot fields, csrf when signed in, own-origin `?from=` only, no-store, no inline
//! script or style); a no-JS POST answers 303 -> sent page or re-renders its refusal in
//! words with the text refilled; JSON clients and the island keep JSON.
#![cfg(feature = "tickets")]

use crate::rig;
use crate::tickets_kit;

#[path = "tickets_kit/page.rs"]
mod page_kit;

use axum::http::{Extensions, HeaderMap, StatusCode};
use lilith_plugin_tickets::web::{Note, View};
use lilithd::wire::tickets_gate::tickets::page::page;
use page_kit::{clean, hidden, nav, no_js};
use rig::parse;
use tickets_kit::{bot_fields, report, rig, user, with};

#[tokio::test]
async fn a_browser_get_is_a_fresh_uncached_site_page() {
    let (r, owner) = rig();
    let (code, head, h) = nav(&r, "/p/tickets/new?from=%2Fdocs%2Fa", None).await;
    assert_eq!(code, 200, "{h}");
    assert_eq!(head.get("cache-control").unwrap(), "no-store");
    assert!(head
        .get("content-type")
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("text/html"));
    assert!(
        h.starts_with("<!doctype html>") && h.contains("class=\"li-site-header\""),
        "{h}"
    );
    assert!(h.contains(
        "<form method=\"post\" enctype=\"multipart/form-data\" action=\"/p/tickets/new\""
    ));
    assert!(h.contains("<h1>Report a problem</h1>"));
    assert_eq!(hidden(&h, "page_url").as_deref(), Some("/docs/a"));
    assert!(hidden(&h, "csrf").is_none(), "anonymous: no csrf");
    clean(&h);
    let (_, _, again) = nav(&r, "/p/tickets/new", None).await;
    let n = hidden(&h, "_n").unwrap();
    assert!(!n.is_empty() && hidden(&again, "_t").is_some());
    assert_ne!(Some(n), hidden(&again, "_n"), "fresh nonce per request");
    for bad in [
        "https%3A%2F%2Fevil.example%2Fx",
        "%2F%2Fevil.example",
        "docs",
    ] {
        let (_, _, h) = nav(&r, &format!("/p/tickets/new?from={bad}"), None).await;
        assert!(hidden(&h, "page_url").is_none(), "{bad} kept");
    }
    let m = user(&r, &owner, "member");
    let (_, _, h) = nav(&r, "/p/tickets/new", Some(&m)).await;
    assert_eq!(hidden(&h, "csrf").as_deref(), Some(m.issued.csrf.as_str()));
}

#[tokio::test]
async fn json_clients_keep_the_field_map() {
    let (r, _) = rig();
    let (code, _, text) = r.call("GET", "/p/tickets/new", None, false, None).await;
    assert_eq!(code, 200);
    assert!(parse(&text)["fields"]["_n"].is_string(), "{text}");
}

#[tokio::test]
async fn a_no_js_report_is_303_to_the_sent_page() {
    let (r, _) = rig();
    let mut all = bot_fields(&r).await;
    all.extend(report("bug"));
    let (code, head, text) = no_js(&r, None, &all).await;
    assert_eq!(code, 303, "{text}");
    let to = head.get("location").unwrap().to_str().unwrap().to_string();
    assert_eq!(to, "/p/tickets/new?sent=1");
    let (code, _, h) = nav(&r, &to, None).await;
    assert!(
        code == 200 && h.contains("role=\"status\">Report #1 received</p>"),
        "{h}"
    );
    assert!(!h.contains("Nocturne queue forgets order"), "number only");
}

#[tokio::test]
async fn refusals_re_render_in_words_with_the_text_refilled() {
    let (r, owner) = rig();
    let (code, head, h) = no_js(&r, None, &report("bug")).await;
    assert_eq!(code, 403, "{h}");
    assert_eq!(head.get("cache-control").unwrap(), "no-store");
    assert!(
        h.contains("role=\"alert\">We could not tell you apart from a bot."),
        "{h}"
    );
    assert!(h.contains("name=\"title\" value=\"Nocturne queue forgets order\""));
    assert!(h.contains(">Reorder, reload: order is lost.</textarea>"));
    assert!(
        hidden(&h, "_n").is_some_and(|n| !n.is_empty()),
        "fresh fields"
    );
    clean(&h);
    let m = user(&r, &owner, "member");
    let (code, _, h) = no_js(&r, Some(&m), &report("bug")).await;
    assert!(
        code == 403 && h.contains("Your session check failed."),
        "{h}"
    );
    let mut all = bot_fields(&r).await;
    all.extend(with(vec![("kind".into(), b"bug".to_vec())], "title", b" "));
    let (code, _, h) = no_js(&r, None, &all).await;
    assert!(code == 422 && h.contains("Please fill in both"), "{h}");
}

#[tokio::test]
async fn the_island_post_stays_json() {
    let (r, owner) = rig();
    let m = user(&r, &owner, "member");
    let (code, v) = tickets_kit::post(&r, Some(&m), true, &report("idea")).await;
    assert_eq!((code, v["number"].as_i64()), (201, Some(1)), "{v}");
}

#[test]
fn without_the_site_the_bare_page_still_serves() {
    let v = View {
        fields: vec![("_t".into(), "t".into()), ("_n".into(), "n".into())],
        note: Some(Note::Sent(4)),
        ..View::default()
    };
    let res = page(&HeaderMap::new(), &Extensions::new(), StatusCode::OK, &v);
    assert_eq!(res.headers().get("cache-control").unwrap(), "no-store");
    let h = futures_body(res);
    assert!(h.starts_with("<!doctype html>") && h.contains("<title>Report a problem</title>"));
    assert!(h.contains("Report #4 received") && h.contains("name=\"_n\" value=\"n\""));
    assert!(!h.contains("<script") && !h.contains("style="));
}

fn futures_body(res: axum::response::Response) -> String {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let b = rt
        .block_on(axum::body::to_bytes(res.into_body(), usize::MAX))
        .unwrap();
    String::from_utf8(b.to_vec()).unwrap()
}
