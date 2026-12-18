//! MSG-04: compliance help. Senders map to the right registration (10DLC, toll-free,
//! short code, Messaging Service, other); the route is `sms.manage` only, says the client
//! registers (never us), never echoes the sender and carries no URL.

use crate::web_rig;

use axum::http::StatusCode;
use lilith_plugin_sms::help::{classify, Kind, GUIDES, WHO};
use web_rig::{call, send, web};

#[test]
fn senders_map_to_their_registration() {
    for (s, k) in [
        ("+17275550134", Kind::Local),
        ("+1 (727) 555-0134", Kind::Local),
        ("+18885550134", Kind::TollFree),
        ("+18335550134", Kind::TollFree),
        ("+18005550134", Kind::TollFree),
        ("+18995550134", Kind::Local),
        ("12345", Kind::ShortCode),
        ("123456", Kind::ShortCode),
        ("MG0123456789abcdef0123456789abcdef", Kind::Service),
        ("MG0123", Kind::Other),
        ("+442071838750", Kind::Other),
        ("7275550134", Kind::Other),
        ("+11275550134", Kind::Other),
        ("", Kind::Other),
        ("call me", Kind::Other),
    ] {
        assert_eq!(classify(s), k, "{s}");
    }
    assert_eq!(Kind::TollFree.guide().id, "toll_free");
    assert_eq!(Kind::Other.guide().id, "other");
}

#[test]
fn guides_say_who_registers_and_carry_no_links_or_prices() {
    assert!(WHO.contains("client registers") && WHO.contains("never register"));
    let local = &GUIDES[0];
    assert!(local.applies.contains("SMS and MMS"), "10DLC covers both");
    for g in &GUIDES {
        let all = [g.title, g.applies]
            .into_iter()
            .chain(g.steps.iter().copied());
        for t in all {
            assert!(!t.contains("http") && !t.contains('$'), "{}: {t}", g.id);
        }
    }
}

#[tokio::test]
async fn route_is_staff_only_and_never_echoes_the_sender() {
    let w = web();
    for who in ["member", "support"] {
        let (c, _) = send(&w.app, call("GET", "/admin/help", who, false, false, "")).await;
        assert_eq!(c, StatusCode::FORBIDDEN, "{who}");
    }
    let (c, v) = send(
        &w.app,
        call("GET", "/admin/help", "admin", false, false, ""),
    )
    .await;
    assert_eq!((c, v["kind"].is_null()), (StatusCode::OK, true));
    assert_eq!(v["who"], WHO);
    assert_eq!(v["guides"].as_array().map(Vec::len), Some(5));
    let path = "/admin/help?sender=%2B18885550134";
    let (c, v) = send(&w.app, call("GET", path, "admin", false, false, "")).await;
    assert_eq!((c, v["kind"].as_str()), (StatusCode::OK, Some("toll_free")));
    assert!(!v.to_string().contains("5550134"), "sender is not echoed");
    let long = format!("/admin/help?sender={}", "1".repeat(41));
    let (_, v) = send(&w.app, call("GET", &long, "admin", false, false, "")).await;
    assert!(v["kind"].is_null(), "an over-long sender is no sender");
    assert!(
        w.audit.lock().unwrap().is_empty(),
        "a read writes no audit row"
    );
}
