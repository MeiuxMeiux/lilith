#![cfg(feature = "mail")]
//! W3-06c: scored spam on the subscribe form is held (fake success to the sender), and the
//! held inbox API needs `comments.moderate` + CSRF. A release subscribes once (a second is
//! a 409 no-op); discard only marks the row (it stays, nothing subscribed).

mod anansi_kit;
use crate::rig;

use anansi_kit::{clock, count, form, post, rig, rows, with, HUMAN_MS};
use lilith_plugin_mail::lists::form::SUBSCRIBED_BODY;
use rig::{parse, Rig};

const PEER: &str = "203.0.113.20";
const LINKS: &str = "http://a.test http://b.test http://c.test http://d.test \
                     http://e.test http://f.test";

/// Post a link-stuffed (spam-scored) subscribe; return the held row's id.
async fn hold(r: &Rig) -> String {
    let fields = with(form(r, PEER).await, "email", "reader@nocturne.test");
    clock().advance(HUMAN_MS);
    let got = post(r, PEER, None, &with(fields, "comment", LINKS)).await;
    assert_eq!(
        (got.0, got.2.as_str()),
        (200, SUBSCRIBED_BODY),
        "spam sees success"
    );
    let q = "SELECT id FROM held_submissions ORDER BY held_ms DESC LIMIT 1";
    let (id,): (String,) = r.booted.state.store.read(|c| c.one(q, [])).unwrap();
    id
}

fn decision(r: &Rig, id: &str) -> Option<String> {
    let q = "SELECT decision FROM held_submissions WHERE id = ?1";
    let (d,): (Option<String>,) = r.booted.state.store.read(|c| c.one(q, [id])).unwrap();
    d
}

#[tokio::test]
async fn held_spam_released_subscribes_once() {
    let r = rig();
    let id = hold(&r).await;
    assert_eq!(rows(&r), (0, 0, 1), "held, not subscribed");
    let owner = r.owner();

    let (code, _, body) = r
        .call("GET", "/admin/api/held", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200, "{body}");
    let held = parse(&body)["held"].clone();
    assert_eq!(held.as_array().unwrap().len(), 1, "{body}");
    assert_eq!(held[0]["id"], id.as_str());
    assert_eq!(held[0]["fields"]["email"], "reader@nocturne.test");
    for own in ["_t", "_n", "website"] {
        assert!(
            held[0]["fields"].get(own).is_none(),
            "{own} is Anansi's, not shown"
        );
    }

    let url = format!("/admin/api/held/{id}/release");
    let (code, _, body) = r.call("POST", &url, Some(&owner), true, None).await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(
        rows(&r),
        (1, 1, 1),
        "subscribed (pending) with one confirm mail"
    );
    assert_eq!(decision(&r, &id).as_deref(), Some("released"));
    let q = "SELECT COUNT(*) FROM mail_outbox WHERE from_addr LIKE 'no-reply@%'";
    assert_eq!(count(&r, q), 1, "the confirm mail has a real sender");

    let (code, _, body) = r.call("POST", &url, Some(&owner), true, None).await;
    assert_eq!(code, 409, "{body}");
    assert_eq!(rows(&r), (1, 1, 1), "a second release is a no-op");
    let q = "SELECT COUNT(*) FROM audit_log WHERE action = 'anansi.held_released'";
    assert_eq!(count(&r, q), 1, "one decision, one audit row");
}

#[tokio::test]
async fn discard_only_marks_the_row() {
    let r = rig();
    let id = hold(&r).await;
    let owner = r.owner();
    let url = format!("/admin/api/held/{id}/discard-mark");
    let (code, _, body) = r.call("POST", &url, Some(&owner), true, None).await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(decision(&r, &id).as_deref(), Some("discarded"));
    assert_eq!(rows(&r), (0, 0, 1), "the row stays; nothing subscribed");
    let (_, _, body) = r
        .call("GET", "/admin/api/held", Some(&owner), false, None)
        .await;
    assert_eq!(
        parse(&body)["held"].as_array().unwrap().len(),
        0,
        "no longer open"
    );
    let rel = format!("/admin/api/held/{id}/release");
    let (code, _, _) = r.call("POST", &rel, Some(&owner), true, None).await;
    assert_eq!(code, 409, "a discarded row cannot be released");
    assert_eq!(rows(&r), (0, 0, 1));
}

#[tokio::test]
async fn held_api_needs_the_perm_and_csrf() {
    let r = rig();
    let id = hold(&r).await;
    let owner = r.owner();
    let editor = r.editor(&owner);
    let url = format!("/admin/api/held/{id}/release");

    let (code, _, _) = r.call("GET", "/admin/api/held", None, false, None).await;
    assert_eq!(code, 401, "signed out");
    let (code, _, _) = r
        .call("GET", "/admin/api/held", Some(&editor), false, None)
        .await;
    assert_eq!(code, 403, "editor lacks anansi.moderate");
    let (code, _, _) = r.call("POST", &url, Some(&editor), true, None).await;
    assert_eq!(code, 403, "editor cannot release");
    let (code, _, _) = r.call("POST", &url, Some(&owner), false, None).await;
    assert_eq!(code, 403, "no CSRF token");
    assert_eq!(decision(&r, &id), None, "every refusal left the row open");
    assert_eq!(rows(&r), (0, 0, 1));
}
