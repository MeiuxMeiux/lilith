//! Security pass 3 (site modules): every route the media, intake, calendar, mail and
//! curtain plugins mount is scanned from source. On the live app an anonymous caller
//! gets a 4xx (never 2xx or 5xx) on every method of every path that `plugin.toml` does
//! not list as public, so a route added later is covered without editing this file.
//! The staff table: a member is 403, a POST without CSRF is 403, the owner passes.
#![cfg(all(
    feature = "intake",
    feature = "calendar",
    feature = "mail",
    feature = "curtain"
))]

#[path = "site_modules_sec_kit/mod.rs"]
mod kit;
use crate::rig;

use kit::{member, mounted, public, sample};
use rig::rig;

#[tokio::test]
async fn anonymous_never_reaches_a_non_public_plugin_route() {
    let r = rig();
    r.enable_all();
    let routes = mounted();
    assert!(routes.len() >= 25, "scanner found too little: {routes:?}");
    for (id, path) in routes {
        for m in ["GET", "POST", "PUT", "DELETE"] {
            if public(&id, m, &path) {
                continue;
            }
            let url = format!("/p/{id}{}", sample(&path));
            let (code, _, body) = r.call(m, &url, None, false, Some("{}")).await;
            assert_eq!(code / 100, 4, "{m} {url}: {code} {body}");
        }
    }
}

/// (method, url) of every staff route; GETs must answer the owner, POSTs need CSRF.
const STAFF: &[(&str, &str)] = &[
    ("GET", "/p/intake/admin/inquiries"),
    ("POST", "/p/intake/admin/inquiries/1/quote"),
    ("POST", "/p/intake/admin/inquiries/1/transition"),
    ("GET", "/p/intake/admin/requests"),
    ("POST", "/p/intake/admin/requests/1/accept"),
    ("GET", "/p/mail/admin/inbox"),
    ("GET", "/p/mail/admin/outbox"),
    ("POST", "/p/mail/admin/compose"),
    ("GET", "/p/mail/admin/templates"),
    ("POST", "/p/mail/admin/preview"),
    ("POST", "/p/mail/admin/broadcasts"),
    ("POST", "/p/mail/admin/broadcasts/1/send"),
    ("GET", "/p/mail/admin/deliverability"),
    ("GET", "/p/curtain/admin"),
    ("POST", "/p/curtain/admin/switch"),
    ("POST", "/p/curtain/admin/links"),
    ("POST", "/p/curtain/admin/links/1/revoke"),
    #[cfg(feature = "media")]
    ("GET", "/p/media/items"),
    #[cfg(feature = "media")]
    ("POST", "/p/media/items/1/meta"),
    #[cfg(feature = "media")]
    ("POST", "/p/media/upload"),
];

#[tokio::test]
async fn staff_routes_refuse_members_and_cross_site_posts() {
    let r = rig();
    r.enable_all();
    let owner = r.step_up(&r.owner());
    let reader = member(&r, &owner);
    let mut bad = Vec::new();
    for (m, url) in STAFF {
        let (code, _, body) = r.call(m, url, Some(&reader), true, Some("{}")).await;
        if code != 403 {
            bad.push(format!("member {m} {url}: {code} {body}"));
        }
        if *m == "POST" {
            let (code, _, _) = r.call(m, url, Some(&owner), false, Some("{}")).await;
            assert_eq!(code, 403, "no CSRF {m} {url}");
        } else {
            let (code, _, body) = r.call(m, url, Some(&owner), true, None).await;
            if code != 200 {
                bad.push(format!("owner {m} {url}: {code} {body}"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[tokio::test]
async fn mail_test_mode_has_no_route_a_staff_member_can_reach() {
    let r = rig();
    r.enable_all();
    let owner = r.step_up(&r.owner());
    let editor = r.editor(&owner);
    for url in [
        "/p/mail/admin/settings",
        "/p/mail/admin/test-mode",
        "/p/mail/settings",
    ] {
        let (code, _, _) = r
            .call("POST", url, Some(&editor), true, Some(r#"{"on":false}"#))
            .await;
        assert_eq!(code / 100, 4, "{url}");
    }
    let q = "SELECT count(*) FROM mail_settings_log";
    let n: (i64,) = r.booted.state.store.read(|c| c.one(q, ())).unwrap();
    assert_eq!(n.0, 0, "nothing changed a mail setting");
}
