//! The lanes: every public route (pages, media, feeds, plugin pages) is curtained; admin,
//! hooks, health and static code assets are open; path tricks fail closed.

use lilith_plugin_curtain::gate::{cookie_token, is_slug, lane, set_cookie, Lane, COOKIE};

/// The host's hook-mounting plugins today.
const MAIL: &[&str] = &["mail"];

#[test]
fn hooks_lane_only_for_plugins_that_mount_hooks() {
    for p in [
        "/p/media/hooks/x",
        "/p/content/hooks/x/y",
        "/p/curtain/hooks/x",
    ] {
        assert_eq!(lane(p, MAIL), Lane::Curtained, "{p}");
    }
    assert_eq!(lane("/p/mail/hooks/abc/inbound", MAIL), Lane::Open);
    let none: &[&str] = &[];
    assert_eq!(
        lane("/p/mail/hooks/abc/inbound", none),
        Lane::Curtained,
        "default empty"
    );
}

#[test]
fn public_routes_are_curtained() {
    for p in [
        "/",
        "/mixes",
        "/gigs/2027",
        "/media/01J/w640.webp",
        "/p/events/feed.ics",
        "/p/events/list.json",
        "/p/intake/form/booking",
        "/p/intake/request",
        "/sitemap.xml",
        "/rss.xml",
        "/llms.txt",
        "/humans.txt",
        "/downloads/stable/x.zip",
        "/listen",
        "/p/curtain/admin",
        "/p/roadmap/",
        "/.well-known/security.txt",
        "/signup",
    ] {
        assert_eq!(lane(p, MAIL), Lane::Curtained, "{p}");
    }
}

#[test]
fn admin_hooks_health_and_code_assets_are_open() {
    for p in [
        "/admin",
        "/admin/",
        "/admin/setup",
        "/admin/api/plugins",
        "/health",
        "/healthz",
        "/version",
        "/assets/app.1234.css",
        "/assets/skin/nocturne/a.woff2",
        "/skin/diy.css",
        "/fonts/x.woff2",
        "/vendor/kit/k.js",
        "/p/mail/hooks/abc/inbound",
        "/p/curtain/enter/abc",
        "/.well-known/acme-challenge/tok",
    ] {
        assert_eq!(lane(p, MAIL), Lane::Open, "{p}");
    }
    assert_eq!(lane("/robots.txt", MAIL), Lane::Robots);
}

#[test]
fn path_tricks_fail_closed() {
    for p in [
        "/admin/../gigs",
        "/admin/./x",
        "/%61dmin",
        "/admin%2f..%2fgigs",
        "//admin",
        "/admin//x",
        "/ADMIN",
        "/adminx",
        "/admin.html",
        "/assets/../media/1/a",
        "/assets/..%2fmedia",
        "/p/mail/hooks",
        "/p/mail/hooks/",
        "/p//hooks/x",
        "/p/curtain/enter/",
        "/p/curtain/enter",
        "/healthz/x",
        "/health.json",
        "/admin\\..\\gigs",
        "/admin/\u{e9}",
        "",
        "admin",
        "/.well-known/acme-challenge/../x",
    ] {
        assert_eq!(lane(p, MAIL), Lane::Curtained, "{p:?}");
    }
}

#[test]
fn preview_cookie_is_found_only_well_formed() {
    let t = "ab".repeat(32);
    let one = format!("a=1; {COOKIE}={t}; b=2");
    assert_eq!(cookie_token([one.as_str()]), Some(t.as_str()));
    assert_eq!(cookie_token(["a=1", one.as_str()]), Some(t.as_str()));
    for bad in [
        format!("{COOKIE}=xyz"),
        format!("{COOKIE}={}", "AB".repeat(32)),
        format!("x{COOKIE}={t}"),
    ] {
        assert_eq!(cookie_token([bad.as_str()]), None, "{bad}");
    }
    let c = set_cookie(&t, 60);
    for flag in [
        "__Host-",
        "Path=/",
        "Max-Age=60",
        "Secure",
        "HttpOnly",
        "SameSite=Lax",
    ] {
        assert!(c.contains(flag), "{c}");
    }
    assert!(!c.contains("Domain"));
}

#[test]
fn teaser_slugs_are_plain() {
    assert!(is_slug("coming-soon") && is_slug("soon2"));
    for bad in ["", "-x", "Soon", "a/b", "a.b", "../x", &"a".repeat(65)] {
        assert!(!is_slug(bad), "{bad}");
    }
}
