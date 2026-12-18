//! DD-17 (threat: unauthenticated reach, CSRF, staff surface): every route household,
//! waivers, runs (day-of included) and crew mount is scanned from source, so a route
//! added later is covered with no edit here.
//! - Anonymous: a 4xx (never 2xx or 5xx) on every method of every non-public path.
//! - A signed-in member without the CSRF header: 403 on every write.
//! - A plain member with CSRF: 403/404 on every staff (`/api/admin`) route and every
//!   day-of route of a run they do not crew; never a 2xx or 5xx.
#![cfg(all(
    feature = "household",
    feature = "waivers",
    feature = "runs",
    feature = "crew"
))]

#[path = "sec_runs_kit/mod.rs"]
mod kit;

use kit::{boot, mounted, public, sample, user};

const WRITES: &[&str] = &["POST", "PUT", "DELETE"];

#[tokio::test]
async fn anonymous_never_reaches_a_non_public_route() {
    let r = boot();
    let routes = mounted();
    assert!(
        routes.len() >= 60,
        "scanner found too little: {}",
        routes.len()
    );
    assert!(
        routes.iter().any(|(_, p)| p.starts_with("/api/day/")),
        "day-of scanned"
    );
    for (id, path) in &routes {
        for m in ["GET", "POST", "PUT", "DELETE"] {
            if public(id, m, path) {
                continue;
            }
            let url = sample(id, path);
            let (code, _, body) = r.call(m, &url, None, false, Some("{}")).await;
            assert_eq!(code / 100, 4, "{m} {url}: {code} {body}");
        }
    }
}

#[tokio::test]
async fn every_write_needs_the_csrf_header() {
    let r = boot();
    let owner = r.owner();
    let member = user(&r, &owner, "Nocturne Member", "member");
    for who in [&owner, &member] {
        for (id, path) in mounted() {
            for m in WRITES {
                let url = sample(&id, &path);
                let (code, _, body) = r.call(m, &url, Some(who), false, Some("{}")).await;
                // 405 = the path has no such method; anything else must be the CSRF 403.
                if code != 405 {
                    assert_eq!(code, 403, "{m} {url} without CSRF: {body}");
                }
            }
        }
    }
}

/// `code METHOD url: body` for every member probe of a staff, day-of or crew route.
async fn member_probes() -> Vec<(u16, String)> {
    let r = boot();
    let owner = r.owner();
    let member = user(&r, &owner, "Nocturne Member", "member");
    let staff = |p: &str| p.contains("/admin") || p.starts_with("/api/day/");
    let crew = |id: &str, p: &str| id == "crew" && p != "/ping";
    let mut out = Vec::new();
    for (id, path) in mounted() {
        if !staff(&path) && !crew(&id, &path) {
            continue;
        }
        for m in ["GET", "POST", "PUT", "DELETE"] {
            let url = sample(&id, &path);
            let (code, _, body) = r.call(m, &url, Some(&member), true, Some("{}")).await;
            out.push((code, format!("{code} {m} {url}: {body}")));
        }
    }
    out
}

#[tokio::test]
async fn a_member_never_passes_a_staff_or_day_of_gate() {
    let bad: Vec<String> = member_probes()
        .await
        .into_iter()
        .filter(|(c, _)| *c < 400 || *c >= 500)
        .map(|(_, l)| l)
        .collect();
    assert!(
        bad.is_empty(),
        "member reached past the gate:\n{}",
        bad.join("\n")
    );
}

/// R1: staff/day-of/crew routes check the permission in a route_layer before any extractor
/// reads the body or query, so a member gets 403, never a 400/422 naming fields. The one
/// 400 left is GET /api/day/runs without ?date: that list is open to every member (it names
/// only the runs they crew), so its query is read past a gate the member passes.
#[tokio::test]
async fn a_member_gets_403_before_any_body_parse() {
    let open = |l: &str| l.starts_with("400 GET ") && l.contains("/api/day/runs:");
    let bad: Vec<String> = member_probes()
        .await
        .into_iter()
        .filter(|(c, l)| !matches!(c, 401 | 403 | 404 | 405) && !open(l))
        .map(|(_, l)| l)
        .collect();
    assert!(
        bad.is_empty(),
        "shape leaks before the gate:\n{}",
        bad.join("\n")
    );
}
