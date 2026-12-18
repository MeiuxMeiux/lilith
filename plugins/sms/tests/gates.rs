//! Quiet hours, the per-day cap and the $0 ledger cap refuse before the provider.

use crate::common;

use common::*;
use lilith_plugin_sms::{outbox_status, Config, Refusal, SmsError, State};

fn refused(e: SmsError) -> Refusal {
    match e {
        SmsError::Refused(r) => r,
        other => panic!("expected a refusal, got {other}"),
    }
}

#[test]
fn zero_ledger_cap_refuses_every_send() {
    let r = rig(); // no cap rows: the ledger's $0 default
    let s = r.sms(config());
    s.set_state(State::Ok, "test", "fixture").unwrap();
    assert!(matches!(
        refused(s.send(&msg("broke")).unwrap_err()),
        Refusal::Budget(_)
    ));
    assert_eq!(r.fake.count(), 0);
    let st = r
        .store
        .read(|t| Ok(outbox_status(t, "broke")))
        .unwrap()
        .unwrap();
    assert_eq!(st, Some(("refused".into(), Some("budget".into()))));
}

#[test]
fn quiet_hours_refuse_then_clear() {
    let r = rig();
    let s = r.ready();
    r.advance(12 * 3_600_000); // 22:00 UTC: inside 21:00-08:00
    assert_eq!(
        refused(s.send(&msg("late")).unwrap_err()),
        Refusal::QuietHours
    );
    r.advance(10 * 3_600_000); // 08:00 next day: window over, the same key retries
    s.send(&msg("late")).unwrap();
    assert_eq!(r.fake.count(), 1);
}

#[test]
fn quiet_hours_follow_the_settings_tz() {
    let r = rig();
    r.fund();
    // 10:00 UTC is 22:00 at UTC+12.
    let s = r.sms(Config {
        tz_offset_min: 720,
        ..config()
    });
    s.set_state(State::Ok, "test", "fixture").unwrap();
    assert_eq!(
        refused(s.send(&msg("tz")).unwrap_err()),
        Refusal::QuietHours
    );
    let open = Config {
        quiet_start_min: 0,
        quiet_end_min: 0,
        ..config()
    };
    assert!(
        !open.quiet(NOW) && !open.quiet(NOW + 12 * 3_600_000),
        "start == end: none"
    );
}

#[test]
fn day_cap_refuses_until_the_next_local_day() {
    let r = rig();
    let s = r.ready(); // day_cap 3
    for i in 0..3 {
        s.send(&msg(&format!("d{i}"))).unwrap();
    }
    assert_eq!(refused(s.send(&msg("d3")).unwrap_err()), Refusal::DayCap);
    assert_eq!(r.fake.count(), 3);
    r.advance(24 * 3_600_000);
    s.send(&msg("d3")).unwrap();
}

#[test]
fn provider_failure_releases_the_hold_and_marks_failed() {
    let r = rig_with(lilith_plugin_sms::FakeProvider::new(ACCOUNT, &[LABEL]).failing("carrier"));
    let s = r.ready();
    assert!(matches!(
        s.send(&msg("f")).unwrap_err(),
        SmsError::Provider(_)
    ));
    let st = r
        .store
        .read(|t| Ok(outbox_status(t, "f")))
        .unwrap()
        .unwrap();
    assert_eq!(st.unwrap().0, "failed");
    let held: (i64,) = r
        .store
        .read(|t| {
            t.one(
                "SELECT COUNT(*) FROM ledger_entries WHERE status = 'held'",
                [],
            )
        })
        .unwrap();
    assert_eq!(held.0, 0, "hold released");
}
