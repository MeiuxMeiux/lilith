//! NIGHT-LILITH-03: a row stuck in `sending` (crash mid-send) is parked as `held` with a
//! reason at the next drain, never re-sent; a row inside the 15 minute lease is left alone.

use crate::common;

use common::{block_on, msg, Fx, NOW};
use mail::send::stale::{LEASE_MS, STUCK};
use mail::send::{drain, enqueue, outbox, Limits, Status, Stream};

const MIN: i64 = 60_000;

/// One row claimed (now `sending`) at `NOW`, then a drain at `NOW + after`.
fn crash_then_drain(after: i64) -> (Fx, mail::send::Drained) {
    let fx = Fx::new();
    enqueue(
        &fx.ctx(),
        &fx.sealer,
        &msg("stuck-1", Stream::Transactional),
        NOW,
    )
    .unwrap();
    outbox::claim(&fx.ctx(), NOW).unwrap().expect("claimed");
    let d = block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW + after)).unwrap();
    (fx, d)
}

fn row(fx: &Fx) -> (Option<Status>, Option<String>, i64) {
    let st = outbox::status(&fx.ctx(), "stuck-1").unwrap();
    let q = "SELECT last_error, attempts FROM mail_outbox WHERE idem_key = 'stuck-1'";
    let (err, n) = fx
        .store
        .read(|c| c.all::<(Option<String>, i64)>(q, []))
        .unwrap()[0]
        .clone();
    (st, err, n)
}

#[test]
fn row_past_the_lease_is_held_and_never_sent() {
    assert_eq!(LEASE_MS, 15 * MIN);
    let (fx, d) = crash_then_drain(16 * MIN);
    assert_eq!(d.stuck, 1, "{d:?}");
    assert_eq!(row(&fx), (Some(Status::Held), Some(STUCK.into()), 1));
    assert!(fx.egress.seen.lock().unwrap().is_empty(), "no send");
    // A later drain leaves it parked: only the admin's requeue brings it back.
    block_on(drain(
        &fx.ctx(),
        &fx.sealer,
        Limits::default(),
        NOW + 60 * MIN,
    ))
    .unwrap();
    assert_eq!(row(&fx).0, Some(Status::Held));
    assert!(fx.egress.seen.lock().unwrap().is_empty(), "still no send");
}

#[test]
fn row_inside_the_lease_is_untouched() {
    let (fx, d) = crash_then_drain(14 * MIN);
    assert_eq!(d.stuck, 0, "{d:?}");
    assert_eq!(row(&fx), (Some(Status::Sending), None, 1));
    assert!(fx.egress.seen.lock().unwrap().is_empty());
}
