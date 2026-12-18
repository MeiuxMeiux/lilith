#![cfg(feature = "mail")]
//! OH-10 (subscribe): no enumeration and no header injection through the public form.
//! A new address, the same address again, an unknown list and a malformed address all
//! get the very same answer; an address carrying CR/LF (a `Bcc:` smuggle) stores nothing
//! and queues no mail.

mod anansi_kit;
use crate::rig;

use anansi_kit::{clock, form, post, rig, rows, with, HUMAN_MS};

/// A fresh form for `peer` with `edits` applied, posted once the time token is ripe.
async fn submit(r: &rig::Rig, peer: &str, edits: &[(&str, &str)]) -> (u16, String, String) {
    let mut fields = form(r, peer).await;
    for (k, v) in edits {
        fields = with(fields, k, v);
    }
    clock().advance(HUMAN_MS);
    post(r, peer, None, &fields).await
}

#[tokio::test]
async fn known_unknown_repeat_and_bad_addresses_answer_alike() {
    let r = rig();
    let first = submit(&r, "203.0.113.41", &[("email", "reader@nocturne.test")]).await;
    assert_eq!(first.0, 200, "{}", first.2);
    assert_eq!(rows(&r), (1, 1, 0), "the real one counts");
    let cases: [&[(&str, &str)]; 3] = [
        &[("email", "reader@nocturne.test")],
        &[("email", "reader@nocturne.test"), ("list", "ghost-list")],
        &[("email", "not an address")],
    ];
    for (i, edits) in cases.iter().enumerate() {
        let got = submit(&r, &format!("203.0.113.{}", 42 + i), edits).await;
        assert_eq!(got, first, "case {i} must look like the real success");
    }
    // Subscriptions stay one, and a repeat of a still-pending address inside the resend
    // window queues no second confirm mail (OH-34: no mail-bombing through the form).
    assert_eq!(
        rows(&r),
        (1, 1, 0),
        "repeat, unknown list, bad address: no new subscriber, no second mail"
    );
    for i in 0..5 {
        let peer = format!("203.0.113.{}", 60 + i);
        let again = submit(&r, &peer, &[("email", "reader@nocturne.test")]).await;
        assert_eq!(again, first, "repeat {i} answers alike");
    }
    assert_eq!(rows(&r).1, 1, "five more repeats: still one confirm mail");
}

#[tokio::test]
async fn crlf_in_the_address_stores_nothing_and_queues_no_mail() {
    let r = rig();
    let smuggles = [
        "reader@nocturne.test\r\nBcc: victim@elsewhere.test",
        "reader@nocturne.test\nSubject: free",
        "\"x\r\nTo: victim@elsewhere.test\"@nocturne.test",
    ];
    let mut answers = Vec::new();
    for (i, s) in smuggles.iter().enumerate() {
        let got = submit(&r, &format!("198.51.100.{}", 10 + i), &[("email", s)]).await;
        assert_eq!(got.0, 200, "{}", got.2);
        answers.push(got);
    }
    assert!(
        answers.windows(2).all(|w| w[0] == w[1]),
        "one answer for all"
    );
    assert_eq!(rows(&r), (0, 0, 0), "nothing stored, nothing queued");
    let q = "SELECT COUNT(*) FROM mail_outbox WHERE instr(to_addr || subject, char(10)) > 0 \
             OR instr(to_addr, 'victim@') > 0";
    assert_eq!(anansi_kit::count(&r, q), 0);
}
