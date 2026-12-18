//! What counts: GET HTML pages (200/404) only; never HEAD, prefetch, bots, admin or
//! plugin paths; GPC/DNT is anonymous; only host, device and region are kept.

use crate::common;

use axum::http::Method;
use common::browser;
use lilith_plugin_visits::classify::{self, classify, country, device, ref_host};

const HTML: &str = "text/html; charset=utf-8";

#[test]
fn a_plain_page_view_counts_with_host_device_and_region_only() {
    let h = browser(&[("referer", "https://Search.Example:443/q?x=nocturne")]);
    let hit = classify(&Method::GET, "/about", &h, 200, HTML).unwrap();
    assert_eq!(hit.path, "/about");
    assert_eq!(hit.ref_host, "search.example");
    assert_eq!(
        (hit.device, hit.country.as_str(), hit.anon),
        ("desktop", "GB", false)
    );
}

#[test]
fn head_prefetch_bots_and_non_pages_never_count() {
    let h = browser(&[]);
    assert!(classify(&Method::HEAD, "/", &h, 200, HTML).is_none());
    assert!(classify(&Method::POST, "/", &h, 200, HTML).is_none());
    for (k, v) in [
        ("sec-purpose", "prefetch;prerender"),
        ("purpose", "prefetch"),
        ("x-moz", "prefetch"),
    ] {
        assert!(
            classify(&Method::GET, "/", &browser(&[(k, v)]), 200, HTML).is_none(),
            "{k}"
        );
    }
    let bot = browser(&[("user-agent", "Mozilla/5.0 (compatible; Googlebot/2.1)")]);
    assert!(classify(&Method::GET, "/", &bot, 200, HTML).is_none());
    let mut no_lang = browser(&[]);
    no_lang.remove("accept-language");
    assert!(classify(&Method::GET, "/", &no_lang, 200, HTML).is_none());
    assert!(classify(&Method::GET, "/", &h, 200, "application/json").is_none());
    assert!(classify(&Method::GET, "/", &h, 301, HTML).is_none());
    assert!(classify(&Method::GET, "/", &h, 500, HTML).is_none());
    for p in [
        "/admin",
        "/admin/x",
        "/p/visits/api/summary",
        "/auth/x",
        "/setup",
    ] {
        assert!(classify(&Method::GET, p, &h, 200, HTML).is_none(), "{p}");
    }
}

#[test]
fn a_404_counts_under_one_bucket_never_the_asked_path() {
    let hit = classify(&Method::GET, "/wp-login.php", &browser(&[]), 404, HTML).unwrap();
    assert_eq!(hit.path, classify::NOT_FOUND);
}

#[test]
fn gpc_or_dnt_makes_the_hit_anonymous() {
    for k in ["sec-gpc", "dnt"] {
        let hit = classify(&Method::GET, "/", &browser(&[(k, "1")]), 200, HTML).unwrap();
        assert!(hit.anon, "{k}");
    }
}

#[test]
fn referrers_keep_the_host_only_and_drop_our_own_and_junk() {
    assert_eq!(
        ref_host("https://u:p@News.Example/a/b?c#d", "x"),
        "news.example"
    );
    assert_eq!(
        ref_host("https://nocturne.example/x", "nocturne.example:8080"),
        ""
    );
    assert_eq!(ref_host("javascript:alert(1)", ""), "");
    assert_eq!(ref_host("https://local/x", ""), "");
    assert_eq!(ref_host("", ""), "");
}

#[test]
fn device_and_region_are_coarse() {
    assert_eq!(
        device("Mozilla/5.0 (iPhone; CPU iPhone OS) Mobile"),
        "mobile"
    );
    assert_eq!(device("Mozilla/5.0 (iPad; CPU OS)"), "tablet");
    assert_eq!(device("Mozilla/5.0 (Windows NT 10.0)"), "desktop");
    assert_eq!(country("pt-br,pt;q=0.9"), "BR");
    assert_eq!(country("fr"), "unknown");
    assert_eq!(country("en-419"), "unknown");
}
