//! The route perms table: every mounted route is listed with its permission, the
//! manifest's public list is exactly the table's public rows, and each admin row
//! refuses anonymous (401) and unpermitted (403) callers and admits a permitted one.

use crate::common;

use common::{rig, send};
use lilith_plugin_events::routes::TABLE;

#[test]
fn manifest_public_routes_match_the_table() {
    let manifest = include_str!("../plugin.toml");
    let line = manifest
        .lines()
        .find(|l| l.starts_with("public = "))
        .unwrap();
    let listed: Vec<String> = TABLE
        .iter()
        .filter(|r| r.2.is_none())
        .map(|r| format!("\"{} {}\"", r.0, r.1))
        .collect();
    assert_eq!(line, format!("public = [{}]", listed.join(", ")));
}

#[test]
fn every_routing_call_is_in_the_table() {
    let src = [
        include_str!("../src/routes.rs"),
        include_str!("../src/admin.rs"),
        include_str!("../src/lib.rs"),
    ];
    let mut mounted = 0;
    for s in src {
        for part in s.split(".route(\"").skip(1) {
            let path = &part[..part.find('"').unwrap()];
            let tail = &part[..part.find('\n').unwrap_or(part.len())];
            for (m, call) in [("GET", "get("), ("POST", "post(")] {
                if tail.contains(call) {
                    mounted += 1;
                    assert!(TABLE.iter().any(|r| r.0 == m && r.1 == path), "{m} {path}");
                }
            }
        }
    }
    assert_eq!(mounted, TABLE.len());
}

#[tokio::test]
async fn admin_rows_enforce_their_permission() {
    let r = rig("events_table");
    let ev = r#"{"title":"Nocturne","kind":"gig","starts_at":1,"tz":"UTC"}"#;
    let id = r
        .svc
        .create("ed", &serde_json::from_str(ev).unwrap())
        .unwrap();
    let hall: lilith_plugin_events::venue::Venue =
        serde_json::from_str(r#"{"name":"Nocturne Hall"}"#).unwrap();
    let vid = r.svc.add_venue("boss", &hall).unwrap();
    for (m, path, perm) in TABLE.iter().filter(|r| r.2.is_some()) {
        let venue = path.starts_with("/admin/venues");
        let path = path
            .replace("{id}", if venue { &vid } else { &id })
            .replace("{file}", "feed.png");
        let body = || match *m {
            "POST" if venue => Some(r#"{"name":"Nocturne Hall"}"#.to_string()),
            "POST" => Some(ev.to_string()),
            _ => None,
        };
        assert_eq!(
            send(&r.svc, m, &path, None, body()).await.0,
            401,
            "{m} {path}"
        );
        assert_eq!(
            send(&r.svc, m, &path, Some("nobody"), body()).await.0,
            403,
            "{m} {path}"
        );
        let who = if *perm == Some("events.manage") {
            "boss"
        } else {
            "ed"
        };
        assert_eq!(
            send(&r.svc, m, &path, Some(who), body()).await.0,
            200,
            "{m} {path}"
        );
    }
}
