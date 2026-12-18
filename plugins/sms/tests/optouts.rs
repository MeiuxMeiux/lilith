//! STOP refuses, START re-allows; opt-out rows cannot be updated or deleted.

use crate::common;

use common::*;
use lilith_plugin_sms::{sig, Refusal, SmsError, Webhook};

const URL: &str = "https://nocturne.example/p/sms/inbound";

fn inbound(s: &lilith_plugin_sms::Sms, body: &str) {
    let p = params(TO, body);
    let signature = sig::sign(SECRET, URL, &p);
    let wh = Webhook {
        url: URL,
        params: &p,
        signature: Some(&signature),
    };
    s.inbound(&|m| sig::tag_with(SECRET, m), &wh, |_| Ok(()))
        .unwrap();
}

#[test]
fn stop_refuses_and_start_reallows() {
    let r = rig();
    let s = r.ready();
    s.send(&msg("before")).unwrap();
    inbound(&s, "  Stop! ");
    let e = s.send(&msg("after-stop")).unwrap_err();
    assert!(matches!(e, SmsError::Refused(Refusal::OptedOut)), "{e}");
    assert_eq!(
        r.fake.count(),
        1,
        "the refused send never reached the provider"
    );
    inbound(&s, "start");
    s.send(&msg("after-start")).unwrap();
    assert_eq!(r.fake.count(), 2);
}

#[test]
fn synonyms_and_spacing() {
    use lilith_plugin_sms::keyword::classify;
    use lilith_plugin_sms::Keyword::*;
    for (body, k) in [
        ("STOP", Some(Stop)),
        ("unsubscribe", Some(Stop)),
        (" opt-out ", Some(Stop)),
        ("Opt Out", Some(Stop)),
        ("cancel.", Some(Stop)),
        ("UN STOP", Some(Start)),
        ("Start", Some(Start)),
        ("yes", Some(Start)),
        ("help?", Some(Help)),
        ("info", Some(Help)),
        ("please stop texting", None),
        ("", None),
        ("stopwatch", None),
    ] {
        assert_eq!(classify(body), k, "{body:?}");
    }
}

#[test]
fn optout_rows_refuse_update_and_delete() {
    let r = rig();
    let s = r.ready();
    s.send(&msg("row")).unwrap();
    inbound(&s, "STOP");
    for sql in [
        "UPDATE sms_optouts_sealed SET action = 'in'",
        "DELETE FROM sms_optouts_sealed WHERE seq > 0",
        "UPDATE sms_state SET state = 'off'",
        "DELETE FROM sms_state WHERE seq > 0",
        "DELETE FROM sms_outbox WHERE id > 0",
    ] {
        let e = r.store.write(|t| t.execute(sql, [])).unwrap_err();
        assert!(e.to_string().contains("sms_"), "{sql}: {e}");
    }
    let n: (i64,) = r
        .store
        .read(|t| t.one("SELECT COUNT(*) FROM sms_optouts_sealed", []))
        .unwrap();
    assert_eq!(n.0, 1);
}

#[test]
fn sent_rows_are_final() {
    let r = rig();
    let s = r.ready();
    s.send(&msg("final")).unwrap();
    let e = r
        .store
        .write(|t| {
            t.execute(
                "UPDATE sms_outbox SET status = 'failed' WHERE idem_key = 'final'",
                [],
            )
        })
        .unwrap_err();
    assert!(e.to_string().contains("sent or immutable"), "{e}");
}

#[test]
fn param_order_does_not_matter() {
    let p = params(TO, "hello");
    let reversed: Vec<_> = p.iter().rev().cloned().collect();
    let good = sig::sign(SECRET, URL, &p);
    assert!(sig::verify(&|m| sig::tag_with(SECRET, m), URL, &reversed, Some(&good)).is_ok());
}
