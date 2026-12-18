//! N7-08 digests: consent gates queueing, the sink port is optional (mail absent =
//! in-site still works), a failed send stays pending, withdrawn consent stops sends.
mod common;

use std::sync::Arc;

use common::notify::{nrig, FakeSink};
use common::{new, text, ADA, BO};
use lilith_plugin_community::Pref;

#[test]
fn no_consent_means_nothing_is_ever_queued() {
    let sink = Arc::new(FakeSink::default());
    let r = nrig("d-consent", Some(sink.clone()));
    r.n.set_pref(BO, Pref::Digest).unwrap();
    let p = r.n.prefs(BO).unwrap();
    assert_eq!(
        (p.mode, p.consent, p.consent_at),
        (Pref::Digest, false, None)
    );
    r.n.post(&new("docs", None, ADA, text("hey @bo"))).unwrap();
    assert_eq!(r.n.unread_count(BO).unwrap(), 1, "in-site still delivered");
    assert_eq!(r.n.run_digest().unwrap(), 0);
    // Confirming later does not sweep up rows made before consent.
    r.n.confirm_digest(BO).unwrap();
    assert_eq!(
        r.n.run_digest().unwrap(),
        0,
        "unconfirmed rows were never queued"
    );
    assert!(sink.sends().is_empty());
}

#[test]
fn consented_digest_sends_once_and_stamps() {
    let sink = Arc::new(FakeSink::default());
    let r = nrig("d-send", Some(sink.clone()));
    r.n.set_pref(BO, Pref::Digest).unwrap();
    r.m.clock.advance(7);
    r.n.confirm_digest(BO).unwrap();
    let p = r.n.prefs(BO).unwrap();
    assert!(p.consent);
    assert_eq!(p.consent_at, Some(r.m.clock.now()), "consent time stored");
    r.n.post(&new("docs", None, ADA, text("one @bo"))).unwrap();
    r.n.post(&new("docs", None, ADA, text("two @bo"))).unwrap();
    // A consenting member who stays on in-site only is not queued.
    r.n.set_pref(ADA, Pref::Site).unwrap();
    r.n.confirm_digest(ADA).unwrap();
    r.n.post(&new("docs", None, BO, text("back @ada"))).unwrap();
    assert_eq!(r.n.run_digest().unwrap(), 1);
    let sends = sink.sends();
    assert_eq!(sends.len(), 1);
    assert_eq!((sends[0].0.as_str(), sends[0].1.len()), (BO, 2));
    assert_eq!(r.n.run_digest().unwrap(), 0, "stamped: never sent twice");
    assert_eq!(
        r.n.unread_count(BO).unwrap(),
        2,
        "digest does not mark read"
    );
}

#[test]
fn mail_absent_in_site_still_works() {
    let r = nrig("d-none", None);
    r.n.set_pref(BO, Pref::Digest).unwrap();
    r.n.confirm_digest(BO).unwrap();
    r.n.post(&new("docs", None, ADA, text("hey @bo"))).unwrap();
    assert_eq!(r.n.run_digest().unwrap(), 0, "no sink: nothing to do");
    assert_eq!(r.n.unread_count(BO).unwrap(), 1);
    // Wiring a sink later picks up the still-pending queued row.
    let sink = Arc::new(FakeSink::default());
    let n = r.n.clone().with_digest(sink.clone());
    assert_eq!(n.run_digest().unwrap(), 1);
    assert_eq!(sink.sends()[0].1.len(), 1);
}

#[test]
fn failed_send_stays_pending_and_withdrawal_stops_it() {
    let sink = Arc::new(FakeSink::default());
    let r = nrig("d-fail", Some(sink.clone()));
    r.n.set_pref(BO, Pref::Digest).unwrap();
    r.n.confirm_digest(BO).unwrap();
    r.n.post(&new("docs", None, ADA, text("hey @bo"))).unwrap();
    *sink.fail.lock().unwrap() = true;
    assert_eq!(r.n.run_digest().unwrap(), 0);
    *sink.fail.lock().unwrap() = false;
    r.n.withdraw_digest(BO).unwrap();
    assert!(!r.n.prefs(BO).unwrap().consent);
    assert_eq!(r.n.run_digest().unwrap(), 0, "withdrawn consent: not sent");
    r.n.confirm_digest(BO).unwrap();
    assert_eq!(
        r.n.run_digest().unwrap(),
        1,
        "pending row survives the failure"
    );
    // Read items drop out of the digest.
    r.n.post(&new("docs", None, ADA, text("again @bo")))
        .unwrap();
    r.n.mark_all_read(BO).unwrap();
    assert_eq!(r.n.run_digest().unwrap(), 0);
    assert!(matches!(
        r.n.confirm_digest("member-ghost"),
        Err(lilith_plugin_community::Error::NotMember)
    ));
}
