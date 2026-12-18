//! W7-05b public routes over a fake host: bot check, throttle, member path, form fields.
//! Caps and image refusals: tests/web_new.rs. Kit: tests/web_kit/mod.rs.
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod media;
mod web_kit;

use web_kit::*;

#[tokio::test]
async fn anonymous_without_a_bot_pass_is_refused_and_nothing_stored() {
    let k = kit("web-anon-no", Fake::default());
    let (code, b) = k.post(&form("bug"), false).await;
    assert_eq!((code, b["error"].as_str()), (403, Some("bot")));
    assert!(k.web.book().list(true).unwrap().is_empty());
}

#[tokio::test]
async fn anonymous_with_a_bot_pass_files_an_anonymous_ticket() {
    let k = kit("web-anon-ok", Fake::bot_ok());
    let (code, b) = k.post(&form("idea"), false).await;
    assert_eq!((code, b), (201, serde_json::json!({ "number": 1 })));
    let t = &k.web.book().list(true).unwrap()[0];
    assert!(matches!(
        t.reporter,
        lilith_plugin_tickets::Reporter::Anon(_)
    ));
    assert_eq!(t.user_agent, "Nocturne-UA/1.0");
}

#[tokio::test]
async fn a_member_with_csrf_skips_the_bot_check_without_csrf_does_not() {
    let k = kit("web-member", Fake::member(true));
    let (code, b) = k.post(&form("question"), false).await;
    assert_eq!((code, b["number"].as_i64()), (201, Some(1)));
    let t = &k.web.book().list(true).unwrap()[0];
    assert_eq!(
        t.reporter,
        lilith_plugin_tickets::Reporter::User("m1".into())
    );
    let k = kit("web-member-nocsrf", Fake::member(false));
    let (code, b) = k.post(&form("bug"), false).await;
    assert_eq!((code, b["error"].as_str()), (403, Some("csrf")));
}

#[tokio::test]
async fn throttled_clients_get_429_with_retry_after() {
    let k = kit("web-slow", Fake::slow());
    let req = k.request(&form("bug"));
    let (code, head, b) = k.send(req).await;
    assert_eq!((code, b["error"].as_str()), (429, Some("slow_down")));
    assert_eq!(head.get("retry-after").unwrap(), "7");
}

#[tokio::test]
async fn malformed_bodies_are_400_and_oversize_bodies_413() {
    let k = kit("web-bad", Fake::bot_ok());
    let (code, b) = k.raw(b"not parts".to_vec()).await;
    assert_eq!((code, b["error"].as_str()), (400, Some("bad_form")));
    let big = vec![b'x'; lilith_plugin_tickets::web::BODY_LIMIT + 1];
    let (code, b) = k.raw(big).await;
    assert_eq!((code, b["error"].as_str()), (413, Some("too_large")));
}

#[tokio::test]
async fn the_form_route_hands_out_a_field_map_with_an_empty_honeypot() {
    let k = kit("web-form", Fake::default());
    let (code, _, b) = k.send(k.get("/new")).await;
    assert_eq!(code, 200);
    assert_eq!(
        b["fields"],
        serde_json::json!({"_t": "t0", "_n": "n0", "website": ""})
    );
    assert!(b.get("csrf").is_none());
    let k = kit("web-form-m", Fake::member(true));
    let (_, _, b) = k.send(k.get("/new")).await;
    assert_eq!(b["csrf"], "tok-m1");
}

#[tokio::test]
async fn a_member_may_send_csrf_as_a_form_field_instead_of_the_header() {
    let k = kit("web-member-field", Fake::member(false));
    let (code, b) = k.post(&with(form("bug"), "csrf", b"tok-m1"), false).await;
    assert_eq!((code, b["number"].as_i64()), (201, Some(1)));
    let k = kit("web-member-field-bad", Fake::member(false));
    let (code, b) = k.post(&with(form("bug"), "csrf", b"tok-xx"), false).await;
    assert_eq!((code, b["error"].as_str()), (403, Some("csrf")));
    assert!(k.web.book().list(true).unwrap().is_empty());
}
