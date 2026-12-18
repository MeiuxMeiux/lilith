//! BETA-SEC-T4b: a report with no `_ps` (the form posted without script) lands in the
//! Anansi held inbox: 200 plus the "awaiting review" page (role=status), no ticket. Its
//! replay or a wrong `_ps` stays 403; held posts are throttled like the rest; a
//! moderator's release files the ticket once (anonymous, audited), a second is a 409.
#![cfg(feature = "tickets")]

use crate::rig;
use crate::tickets_kit;

#[path = "tickets_kit/page.rs"]
#[allow(dead_code)] // shared kit: `nav` is used by tickets_page.rs only
mod page_kit;

use page_kit::{clean, hidden, no_js};
use rig::{parse, Rig};
use serde_json::json;
use tickets_kit::{post, raw_fields, report, rig};

type Fields = Vec<(String, Vec<u8>)>;

fn count(r: &Rig, q: &str) -> i64 {
    let (n,): (i64,) = r.booted.state.store.read(|c| c.one(q, [])).unwrap();
    n
}

const TICKETS: &str = "SELECT COUNT(*) FROM tickets_tickets";
const HELD: &str = "SELECT COUNT(*) FROM held_submissions WHERE route = '/p/tickets/new'";

/// Fresh, unsolved guard fields plus a Nocturne report (what a no-JS browser sends).
async fn unsolved(r: &Rig) -> Fields {
    let mut f = raw_fields(r).await;
    f.extend(report("bug"));
    f
}

#[tokio::test]
async fn no_js_post_is_held_with_a_status_page_and_no_ticket() {
    let (r, _) = rig();
    let f = unsolved(&r).await;
    let (code, head, h) = no_js(&r, None, &f).await;
    assert_eq!(code, 200, "{h}");
    assert_eq!(head.get("cache-control").unwrap(), "no-store");
    assert!(
        h.contains("role=\"status\">Received, awaiting review."),
        "{h}"
    );
    assert!(!h.contains("role=\"alert\""), "{h}");
    assert!(
        !h.contains("Nocturne queue forgets order"),
        "form comes back empty"
    );
    assert!(
        hidden(&h, "_n").is_some_and(|n| !n.is_empty()),
        "fresh fields"
    );
    clean(&h);
    assert_eq!((count(&r, HELD), count(&r, TICKETS)), (1, 0));
    let (code, _, h) = no_js(&r, None, &f).await;
    assert_eq!(code, 403, "a replayed no-JS post is a trap: {h}");
    assert_eq!(count(&r, HELD), 1, "the replay is not held");
}

#[tokio::test]
async fn json_no_pow_is_200_held_and_wrong_pow_stays_403() {
    let (r, _) = rig();
    let (code, v) = post(&r, None, false, &unsolved(&r).await).await;
    assert_eq!((code, v), (200, json!({ "held": true })));
    let mut wrong = unsolved(&r).await;
    wrong.push(("_ps".into(), b"x".to_vec()));
    let (code, v) = post(&r, None, false, &wrong).await;
    assert_eq!((code, v), (403, json!({ "error": "bot" })), "wrong _ps");
    let mut blank = unsolved(&r).await;
    blank.retain(|(k, _)| k != "kind");
    let (code, _) = post(&r, None, false, &blank).await;
    assert_eq!(code, 403, "a post that could never file is not held");
    assert_eq!((count(&r, HELD), count(&r, TICKETS)), (1, 0));
}

#[tokio::test]
async fn held_posts_are_throttled_like_the_rest() {
    let (r, _) = rig();
    let mut codes = Vec::new();
    for _ in 0..6 {
        codes.push(post(&r, None, false, &unsolved(&r).await).await.0);
    }
    assert_eq!(
        codes,
        [200, 200, 200, 200, 200, 429],
        "burst 5, then slow_down"
    );
    assert_eq!(count(&r, HELD), 5);
}

#[tokio::test]
async fn release_files_the_ticket_once() {
    let (r, owner) = rig();
    assert_eq!(post(&r, None, false, &unsolved(&r).await).await.0, 200);
    let (code, _, body) = r
        .call("GET", "/admin/api/held", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200, "{body}");
    let row = parse(&body)["held"][0].clone();
    assert_eq!(row["route"], "/p/tickets/new");
    assert_eq!(row["fields"]["title"], "Nocturne queue forgets order");
    assert!(
        row["fields"].get("_pc").is_none(),
        "Anansi's own fields hidden"
    );
    let url = format!("/admin/api/held/{}/release", row["id"].as_str().unwrap());
    let (code, _, body) = r.call("POST", &url, Some(&owner), true, None).await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(count(&r, TICKETS), 1, "released: one ticket");
    let q = "SELECT COUNT(*) FROM tickets_tickets WHERE reporter_kind = 'anon'";
    assert_eq!(count(&r, q), 1, "anonymous reporter");
    let q = "SELECT COUNT(*) FROM audit_log WHERE action = 'tickets.create' \
             AND actor = 'anon' AND data LIKE '%\"via\":\"held\"%'";
    assert_eq!(count(&r, q), 1, "audited, no user text");
    let (code, _, body) = r.call("POST", &url, Some(&owner), true, None).await;
    assert_eq!(code, 409, "{body}");
    assert_eq!(count(&r, TICKETS), 1, "a second release files nothing");
}
