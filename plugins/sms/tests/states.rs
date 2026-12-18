//! Off (the default) and capped never reach the provider; account pin; labels.

use crate::common;

use common::*;
use lilith_plugin_sms::{FakeProvider, Mode, Refusal, SmsError, State};

#[test]
fn default_is_off_and_never_touches_the_provider() {
    let r = rig();
    r.fund();
    let s = r.sms(config());
    assert_eq!(s.state().unwrap(), State::Off);
    assert!(matches!(s.mode().unwrap(), Mode::Inert(State::Off)));
    for i in 0..5 {
        let e = s.send(&msg(&format!("off-{i}"))).unwrap_err();
        assert!(
            matches!(e, SmsError::Refused(Refusal::NotOk(State::Off))),
            "{e}"
        );
    }
    assert_eq!(r.fake.count(), 0, "off: no call reached the provider");
}

#[test]
fn inert_states_have_no_handle_and_non_ok_live_states_refuse_sends() {
    let r = rig();
    r.fund();
    let s = r.sms(config());
    for st in [State::Capped, State::Down, State::NotSetUp, State::Off] {
        s.set_state(st, "test", "fixture").unwrap();
        assert!(matches!(s.mode().unwrap(), Mode::Inert(x) if x == st));
        assert!(s.send(&msg(&format!("k-{}", st.as_str()))).is_err());
    }
    for st in [State::Untested, State::Degraded] {
        s.set_state(st, "test", "fixture").unwrap();
        let e = s.send(&msg(&format!("k-{}", st.as_str()))).unwrap_err();
        assert!(
            matches!(e, SmsError::Refused(Refusal::NotOk(x)) if x == st),
            "{e}"
        );
    }
    assert_eq!(r.fake.count(), 0);
}

#[test]
fn empty_account_reads_not_set_up() {
    let r = rig();
    let s = r.sms(lilith_plugin_sms::Config::default());
    s.set_state(State::Ok, "test", "fixture").unwrap();
    assert_eq!(s.state().unwrap(), State::NotSetUp);
    assert!(matches!(s.mode().unwrap(), Mode::Inert(State::NotSetUp)));
}

#[test]
fn ok_sends_with_pinned_account_and_label() {
    let r = rig();
    let s = r.ready();
    let sent = s.send(&msg("one")).unwrap();
    assert!(!sent.duplicate);
    let calls = r.fake.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        (calls[0].account.as_str(), calls[0].label.as_str()),
        (ACCOUNT, LABEL)
    );
    let again = s.send(&msg("one")).unwrap();
    assert!(again.duplicate, "same key sends once");
    assert_eq!(r.fake.count(), 1);
}

#[test]
fn account_mismatch_is_refused_before_the_provider() {
    let r = rig_with(FakeProvider::new("acct-other", &[LABEL]));
    let s = r.ready();
    assert!(matches!(
        s.send(&msg("m")).unwrap_err(),
        SmsError::AccountMismatch
    ));
    assert_eq!(r.fake.count(), 0, "pin checked before any call");
    let status = r
        .store
        .read(|t| Ok(lilith_plugin_sms::outbox_status(t, "m")))
        .unwrap();
    assert_eq!(status.unwrap().unwrap().0, "failed");
}

#[test]
fn unlabelled_resource_is_refused_by_the_provider() {
    let r = rig_with(FakeProvider::new(ACCOUNT, &["lilith:nocturne:billing"]));
    let s = r.ready();
    let e = s.send(&msg("u")).unwrap_err();
    assert!(
        matches!(e, SmsError::Provider(ref w) if w.contains(LABEL)),
        "{e}"
    );
}
