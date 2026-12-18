//! The worker: delays, retries with backoff, holds (never dropped), failures, group caps,
//! crash recovery without double sends.

use crate::common;

use common::{msg, rig, status, worker};
use lilith_plugin_channels::*;

#[test]
fn delay_waits_and_rate_limit_retries_with_backoff() {
    let r = rig();
    r.outbox
        .enqueue(&Msg {
            delay_ms: 60_000,
            ..msg("later")
        })
        .unwrap();
    let (w, lb) = worker(&r, Caps::default());
    assert_eq!(w.step(10).unwrap(), Stepped::default(), "not due yet");
    r.advance(60_000);
    lb.fail_next([
        SendError::RateLimited,
        SendError::Transient("timeout".into()),
    ]);
    assert_eq!(w.step(10).unwrap().retried, 1);
    let row = &r.outbox.rows().unwrap()[0];
    assert_eq!((row.status.as_str(), row.attempts), ("queued", 1));
    assert!(row.last_error.contains("rate limited"));
    assert_eq!(w.step(10).unwrap(), Stepped::default(), "backing off");
    r.advance(30_000);
    assert_eq!(w.step(10).unwrap().retried, 1);
    r.advance(60_000);
    assert_eq!(w.step(10).unwrap().sent, 1);
    assert_eq!(lb.delivered().len(), 1);
}

#[test]
fn off_window_and_cap_hold_blocked_fails_and_release_requeues() {
    let r = rig();
    let a = r.outbox.enqueue(&msg("a")).unwrap();
    r.outbox.enqueue(&msg("b")).unwrap();
    r.outbox
        .enqueue(&Msg {
            channel: "nowhere".into(),
            ..msg("c")
        })
        .unwrap();
    let (w, lb) = worker(&r, Caps::default());
    lb.fail_next([SendError::WindowClosed, SendError::Blocked]);
    assert_eq!(
        w.step(10).unwrap(),
        Stepped {
            held: 2,
            failed: 1,
            ..Stepped::default()
        }
    );
    assert_eq!(status(&r), ["held", "failed", "held"]);
    assert!(r.outbox.rows().unwrap()[2]
        .last_error
        .contains("no adapter"));
    lb.set_health(Health::Off);
    assert!(r.outbox.release(a).unwrap());
    assert!(!r.outbox.release(a).unwrap(), "only a held row releases");
    assert_eq!(
        w.step(10).unwrap().held,
        1,
        "switched off: held again, never dropped"
    );
    lb.set_health(Health::Ok);
    r.outbox.release(a).unwrap();
    assert_eq!(w.step(10).unwrap().sent, 1);
}

#[test]
fn groups_need_the_capability() {
    let r = rig();
    r.outbox
        .enqueue(&Msg {
            to: Peer {
                id: "g1".into(),
                group: true,
            },
            ..msg("hello group")
        })
        .unwrap();
    let (w, lb) = worker(&r, Caps::default());
    assert_eq!(w.step(10).unwrap().failed, 1);
    assert!(lb.delivered().is_empty());
}

#[test]
fn retries_give_up_after_max_attempts() {
    let r = rig();
    r.outbox.enqueue(&msg("x")).unwrap();
    let (mut w, lb) = worker(&r, Caps::default());
    w.max_attempts = 2;
    lb.fail_next([SendError::RateLimited, SendError::RateLimited]);
    w.step(10).unwrap();
    r.advance(3_600_000);
    assert_eq!(w.step(10).unwrap().failed, 1);
    assert_eq!(status(&r), ["failed"]);
}

#[test]
fn split_message_resumes_after_a_crash_without_double_sending() {
    let r = rig();
    let long = "First part of the note.\n\nSecond part of the note.\n\nThird part here.";
    let id = r.outbox.enqueue(&msg(long)).unwrap();
    let caps = Caps {
        buttons: true,
        max_text: 26,
        ..Caps::default()
    };
    let (w, lb) = worker(&r, caps);
    // A worker claimed the row, delivered part 0, wrote the progress, then died.
    let crash = "UPDATE channels_outbox SET status = 'sending', parts_sent = 1";
    r.store.write(|c| c.execute(crash, [])).unwrap();
    assert_eq!(
        w.step(10).unwrap(),
        Stepped::default(),
        "a sending row is not due"
    );
    assert_eq!(r.outbox.recover().unwrap(), 1);
    assert_eq!(w.step(10).unwrap().sent, 1);
    let got = lb.delivered();
    let keys: Vec<&str> = got.iter().map(|m| m.idem_key.as_str()).collect();
    assert_eq!(
        keys,
        [format!("{id}:1"), format!("{id}:2")],
        "part 0 is not sent again"
    );
    assert!(got[0].buttons.is_empty());
    assert_eq!(got[1].buttons, ["Yes", "No"]);
    assert_eq!(r.outbox.rows().unwrap()[0].parts_sent, 3);
}
