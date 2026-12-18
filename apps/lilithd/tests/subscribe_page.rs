#![cfg(all(feature = "mail", feature = "content"))]
//! OH-08c: with the site on, the public subscribe page wears the site skin (stylesheet,
//! header, footer) and a plain form the skin styles (no `li-*` elements nothing loads),
//! bot-guard fields intact; a ham post is still only pending (double opt-in) and its
//! success wears the same chrome. Site off: the bare page, as before.

mod anansi_kit;
use crate::rig;

use anansi_kit::{clock, form, post, req, rig, rows, with, FORM, HUMAN_MS};

const PEER: &str = "203.0.113.31";

async fn site_on(r: &rig::Rig) {
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
}

fn skinned(h: &str) {
    let h = h.replace("&#x2f;", "/");
    assert!(
        h.contains("<link rel=\"stylesheet\" href=\"/assets/"),
        "{h}"
    );
    assert!(h.contains("<header") && h.contains("<footer"), "{h}");
    assert_eq!(h.matches("<main").count(), 1, "{h}");
    assert!(!h.contains("<li-input") && !h.contains("<li-button"), "{h}");
    assert!(!h.contains(" style=") && !h.contains("<script>"), "{h}");
}

#[tokio::test]
async fn subscribe_page_wears_the_skin_and_keeps_its_guard() {
    let r = rig();
    site_on(&r).await;
    let (code, res, h) = r.send(req("GET", FORM, PEER, None, "")).await;
    assert_eq!(code, 200, "{h}");
    skinned(&h);
    let cache = res
        .headers()
        .get("cache-control")
        .and_then(|v| v.to_str().ok());
    assert_eq!(cache, Some("no-store"), "a nonce is good once");
    assert!(
        h.contains("<form class=\"li-contact li-subscribe-form\""),
        "{h}"
    );
    assert!(h.contains("<input type=\"email\" name=\"email\""), "{h}");
    assert!(h.contains("class=\"li-contact-send\""), "{h}");
    assert!(
        h.contains("<div class=\"li-hp\" aria-hidden=\"true\" hidden>"),
        "{h}"
    );

    let fields = form(&r, PEER).await;
    let names: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
    for n in ["list", "_t", "_n", "website"] {
        assert!(names.contains(&n), "guard field {n}: {names:?}");
    }
    clock().advance(HUMAN_MS);
    let got = post(
        &r,
        PEER,
        None,
        &with(fields, "email", "reader@nocturne.test"),
    )
    .await;
    assert_eq!(got.0, 200, "{}", got.2);
    skinned(&got.2);
    assert!(got.2.contains("<h1>Check your inbox</h1>"), "{}", got.2);
    assert_eq!(rows(&r), (1, 1, 0), "pending row + one queued confirm");
    let q = "SELECT COUNT(*) FROM mail_subscriptions WHERE status = 'pending'";
    assert_eq!(anansi_kit::count(&r, q), 1, "double opt-in: still pending");
}

#[tokio::test]
async fn a_trap_post_wears_the_same_chrome_as_a_real_one() {
    let r = rig();
    site_on(&r).await;
    let fields = form(&r, PEER).await;
    clock().advance(HUMAN_MS);
    let trap = with(fields, "website", "nocturne.test");
    let got = post(&r, PEER, None, &trap).await;
    assert_eq!(got.0, 200, "{}", got.2);
    skinned(&got.2);
    assert!(got.2.contains("<h1>Check your inbox</h1>"), "{}", got.2);
    assert_eq!(rows(&r), (0, 0, 0), "a trap keeps nothing");
}

#[tokio::test]
async fn site_off_keeps_the_bare_page() {
    let r = rig();
    let (code, _, h) = r.send(req("GET", FORM, PEER, None, "")).await;
    assert_eq!(code, 200, "{h}");
    assert!(!h.contains("<header"), "{h}");
    assert!(h.contains("<input type=\"email\" name=\"email\""), "{h}");
}
