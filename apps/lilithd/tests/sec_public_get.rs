//! NIGHT-LILITH-05: a public GET never writes. Scanners and link prefetch hit every GET,
//! so on a seeded site (every compiled plugin on, funnels, a pending subscriber, a preview
//! link) each open path is fetched twice signed-out and the store snapshot (row counts
//! plus status-like columns of every table) must not move outside a short allowlist.
#![cfg(all(
    feature = "funnels",
    feature = "mail",
    feature = "curtain",
    feature = "content"
))]

mod funnels_kit;
mod sec_public_get_kit;

use funnels_kit::{req, site};
use sec_public_get_kit::{seed, snapshot};

/// Tables a public GET may move, each with why.
const MAY_CHANGE: &[&str] = &[
    // Funnel view counters: one row per (day, step, variant, event), counts only, no person.
    "funnels_daily",
];

/// Open-lane GET paths; `{optin}` and `{door}` take the seeded tokens.
const PATHS: &[&str] = &[
    "/",
    "/about",
    "/nope/x",
    "/robots.txt",
    "/sitemap.xml",
    "/rss.xml",
    "/humans.txt",
    "/llms.txt",
    "/.well-known/security.txt",
    "/health",
    "/healthz",
    "/version",
    "/feed.json",
    "/feed.ics",
    "/p/mail/lists/confirm/{optin}",
    "/p/mail/lists/export/{optin}",
    "/p/mail/lists/unsubscribe/{optin}",
    "/p/mail/lists/subscribe",
    "/p/funnels/launch",
    "/p/funnels/launch/1",
    "/p/funnels/launch/2",
    "{door}",
    "/p/events/feed.ics",
    "/p/events/list.json",
    "/p/roadmap/feed.json",
    "/p/content/search?q=nocturne",
    "/p/roadmap/search?q=nocturne",
    "/p/community/mod/rules",
    "/p/commerce/catalog",
    "/p/commerce/cart",
    "/p/pricing/book",
    "/p/intake/availability",
    "/p/intake/slots",
    "/p/desk/stories",
    "/p/content/ping",
];

/// Paths that must reach their real handler (a 404 here would make the sweep vacuous).
const LIVE: &[(&str, u16)] = &[
    ("/about", 200),
    ("/p/mail/lists/confirm/{optin}", 200),
    ("/p/funnels/launch", 200),
    ("{door}", 303),
];

#[tokio::test]
async fn public_gets_never_write() {
    let (r, _, _) = site();
    r.enable_all();
    let s = seed(&r).await;
    let before = snapshot(&r);
    for p in PATHS {
        let url = p.replace("{optin}", &s.optin).replace("{door}", &s.door);
        for _ in 0..2 {
            let (code, _, _) = r.send(req("GET", &url, &[], "")).await;
            assert!(code < 500, "{url}: {code}");
            if let Some((_, want)) = LIVE.iter().find(|(x, _)| x == p) {
                assert_eq!(code, *want, "{url}");
            }
        }
        let now = snapshot(&r);
        for (t, v) in &now {
            if before.get(t) != Some(v) && !MAY_CHANGE.contains(&t.as_str()) {
                panic!("GET {p} wrote {t}: {:?} -> {v}", before.get(t));
            }
        }
    }
    assert!(PATHS.len() >= 20 && MAY_CHANGE.len() <= 4);
}
