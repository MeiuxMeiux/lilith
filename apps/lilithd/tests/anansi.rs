#![cfg(feature = "mail")]
//! W3-06c: the public subscribe form behind Anansi, end to end through the app. A ham
//! submit leaves a pending row and one queued confirm mail (no live send); a trap (honeypot,
//! replayed token) answers the very same success and stores nothing; a forged
//! `X-Forwarded-For` from an untrusted peer is ignored. Time moves by a manual clock.

mod anansi_kit;

use anansi_kit::{clock, form, post, rig, rows, with, HUMAN_MS};
use lilith_plugin_mail::lists::form::{SUBSCRIBED_BODY, SUBSCRIBED_TYPE};

const PEER: &str = "203.0.113.9";

fn is_success(got: &(u16, String, String)) {
    assert_eq!(got.0, 200, "{}", got.2);
    assert_eq!(got.1, SUBSCRIBED_TYPE);
    assert_eq!(got.2, SUBSCRIBED_BODY);
}

#[tokio::test]
async fn ham_subscribe_is_pending_with_one_confirm_mail() {
    let r = rig();
    let fields = form(&r, PEER).await;
    let names: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
    for n in ["list", "_t", "_n", "website"] {
        assert!(names.contains(&n), "form renders {n}: {names:?}");
    }
    clock().advance(HUMAN_MS);
    let got = post(
        &r,
        PEER,
        None,
        &with(fields, "email", "reader@nocturne.test"),
    )
    .await;
    is_success(&got);
    assert_eq!(
        rows(&r),
        (1, 1, 0),
        "one pending row, one confirm mail, nothing held"
    );
    let q = "SELECT COUNT(*) FROM mail_subscriptions WHERE status = 'pending'";
    assert_eq!(anansi_kit::count(&r, q), 1);
    let q = "SELECT COUNT(*) FROM mail_outbox WHERE status = 'queued' AND idem_key LIKE 'optin:%'";
    assert_eq!(anansi_kit::count(&r, q), 1, "queued, not sent");
}

#[tokio::test]
async fn honeypot_answers_the_same_success_and_stores_nothing() {
    let r = rig();
    let fields = form(&r, PEER).await;
    clock().advance(HUMAN_MS);
    let fields = with(fields, "email", "reader@nocturne.test");
    let got = post(&r, PEER, None, &with(fields, "website", "nocturne.test")).await;
    is_success(&got);
    assert_eq!(rows(&r), (0, 0, 0), "a trap keeps nothing");
}

#[tokio::test]
async fn a_replayed_token_answers_a_fake_success() {
    let r = rig();
    let fields = with(form(&r, PEER).await, "email", "first@nocturne.test");
    clock().advance(HUMAN_MS);
    is_success(&post(&r, PEER, None, &fields).await);
    assert_eq!(rows(&r), (1, 1, 0), "the first use counts");
    // The same time token and nonce again: single use, faked, nothing new stored.
    let again = with(fields, "email", "second@nocturne.test");
    is_success(&post(&r, PEER, None, &again).await);
    assert_eq!(rows(&r), (1, 1, 0), "a replay stores nothing");
}

#[tokio::test]
async fn forged_forwarded_for_from_an_untrusted_peer_is_ignored() {
    let r = rig();
    let send = |peer: &'static str, xff: Option<&'static str>, email: &'static str| {
        let r = &r;
        async move {
            let fields = form(r, peer).await;
            clock().advance(HUMAN_MS);
            is_success(&post(r, peer, xff, &with(fields, "email", email)).await);
        }
    };
    send(PEER, Some("198.51.100.7"), "forged@nocturne.test").await;
    send(PEER, None, "plain@nocturne.test").await;
    send("203.0.113.10", None, "other@nocturne.test").await;
    let q = "SELECT ip_hash FROM mail_consent ORDER BY id";
    let hashes: Vec<(Option<String>,)> = r.booted.state.store.read(|c| c.all(q, [])).unwrap();
    assert_eq!(hashes.len(), 3, "{hashes:?}");
    assert!(
        hashes.iter().all(|h| h.0.is_some()),
        "the client IP is recorded"
    );
    assert_eq!(
        hashes[0], hashes[1],
        "X-Forwarded-For from an untrusted peer is not read"
    );
    assert_ne!(
        hashes[1], hashes[2],
        "a different peer is a different client"
    );
}
