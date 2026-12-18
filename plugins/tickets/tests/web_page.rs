//! W7-05g no-JS page over the fake host: HTML GET/POST negotiation, the 303 after a
//! filed report, refusals re-rendered with the same status and the text refilled.
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod media;
mod web_kit;

use axum::body::Body;
use axum::extract::Request;
use lilith_plugin_tickets::web::words::words;
use web_kit::*;

const HTML: &str = "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8";

fn paged(f: Fake) -> Fake {
    Fake { page: true, ..f }
}

fn nav(path: &str, accept: &str) -> Request<Body> {
    let r = Request::get(path).header("accept", accept);
    r.body(Body::empty()).unwrap()
}

fn no_js(k: &Kit, parts: &[(String, Vec<u8>)]) -> Request<Body> {
    let mut r = k.request(parts);
    r.headers_mut().insert("accept", HTML.parse().unwrap());
    r
}

#[tokio::test]
async fn a_browser_get_is_the_page_with_fresh_fields_and_no_store() {
    let k = kit("page-get", paged(Fake::member(false)));
    let (code, head, b) = k.text(nav("/new?from=%2Fdocs%2Fa+b&sent=7", HTML)).await;
    assert_eq!(code, 200);
    assert_eq!(head.get("cache-control").unwrap(), "no-store");
    assert!(
        b.contains(r#"("_t", "t0"), ("_n", "n0"), ("website", "")"#),
        "{b}"
    );
    assert!(b.contains(r#"csrf: Some("tok-m1")"#) && b.contains(r#"page_url: "/docs/a b""#));
    assert!(b.contains("note: Some(Sent(7))"), "{b}");
    let (_, _, b) = k.text(nav("/new?sent=7x&from=%zz", HTML)).await;
    assert!(
        b.contains("note: None") && b.contains(r#"page_url: """#),
        "{b}"
    );
}

#[tokio::test]
async fn json_clients_and_hosts_without_pages_keep_the_json_fields() {
    let k = kit("page-json", paged(Fake::default()));
    let (code, head, b) = k.send(nav("/new", "application/json")).await;
    assert_eq!(
        (code, head.get("cache-control").unwrap().to_str().unwrap()),
        (200, "no-store")
    );
    assert_eq!(b["fields"]["_t"], "t0");
    let k = kit("page-none", Fake::default());
    let (_, head, b) = k.send(nav("/new", HTML)).await;
    assert_eq!(head.get("content-type").unwrap(), "application/json");
    assert_eq!(b["fields"]["_n"], "n0");
}

#[tokio::test]
async fn a_filed_no_js_report_is_a_303_to_the_sent_page() {
    let k = kit("page-201", paged(Fake::bot_ok()));
    let (code, head, b) = k.text(no_js(&k, &form("bug"))).await;
    assert_eq!((code, b.as_str()), (303, ""));
    assert_eq!(head.get("location").unwrap(), "/p/tickets/new?sent=1");
    assert_eq!(head.get("cache-control").unwrap(), "no-store");
    assert_eq!(k.web.book().list(true).unwrap().len(), 1);
}

#[tokio::test]
async fn refusals_re_render_with_the_same_status_and_the_text_refilled() {
    let k = kit("page-403", paged(Fake::default()));
    let (code, head, b) = k.text(no_js(&k, &form("bug"))).await;
    assert_eq!(code, 403);
    assert_eq!(head.get("cache-control").unwrap(), "no-store");
    assert!(b.contains(r#"note: Some(Refused("bot"))"#), "{b}");
    assert!(b.contains(r#"title: "Nocturne queue forgets order""#));
    assert!(b.contains(r#"body: "Reorder, reload: order is lost.""#));
    assert!(b.contains(r#"("_t", "t0")"#), "fresh fields");
    let k = kit("page-csrf", paged(Fake::member(false)));
    let (code, _, b) = k.text(no_js(&k, &form("bug"))).await;
    assert!(code == 403 && b.contains(r#"Refused("csrf")"#), "{b}");
    let k = kit("page-422", paged(Fake::bot_ok()));
    let (code, _, b) = k.text(no_js(&k, &with(form("bug"), "title", b"  "))).await;
    assert!(code == 422 && b.contains(r#"Refused("empty")"#), "{b}");
    assert!(k.web.book().list(true).unwrap().is_empty());
    let k = kit("page-429", paged(Fake::slow()));
    let (code, head, b) = k.text(no_js(&k, &form("bug"))).await;
    assert!(code == 429 && b.contains(r#"Refused("slow_down")"#), "{b}");
    assert_eq!(head.get("retry-after").unwrap(), "7");
}

#[tokio::test]
async fn the_island_post_stays_json_even_when_html_is_accepted() {
    let k = kit("page-island", paged(Fake::member(true)));
    let mut r = no_js(&k, &form("bug"));
    r.headers_mut()
        .insert("x-csrf-token", "tok-m1".parse().unwrap());
    let (code, b) = {
        let (c, _, b) = k.send(r).await;
        (c, b)
    };
    assert_eq!((code, b["number"].as_i64()), (201, Some(1)));
    let k = kit("page-island-json", paged(Fake::bot_ok()));
    let (code, b) = k.post(&form("idea"), false).await;
    assert_eq!((code, b["number"].as_i64()), (201, Some(1)));
}

#[test]
fn every_refusal_code_has_its_own_words() {
    let other = words("nope");
    for c in [
        "bot",
        "csrf",
        "slow_down",
        "empty",
        "too_long",
        "bad_text",
        "bad_kind",
    ] {
        assert_ne!(words(c), other, "{c}");
    }
    for c in [
        "too_many_shots",
        "too_large",
        "bad_image",
        "bad_url",
        "over_quota",
        "bad_form",
    ] {
        assert_ne!(words(c), other, "{c}");
    }
}
