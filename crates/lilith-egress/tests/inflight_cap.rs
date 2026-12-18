//! SEC1-E5B: per-capability in-flight caps, end to end and offline. Its own test binary
//! (one test fn), so nothing else shares the process-wide gates. Live calls park in a
//! resolver that never answers until their deadline; replay calls use recorded fixtures.

mod inflight_kit;

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use inflight_kit::{cap, park, registry, until, Count, Never, OK};
use lilith_egress::{
    in_flight, in_flight_for, Egress, EgressError, Request, CAP_IN_FLIGHT, MAX_IN_FLIGHT,
};

#[tokio::test]
async fn per_capability_cap_global_cap_and_permit_release() {
    let ledger = Arc::new(Count::default());
    let live = Arc::new(Egress::live_with(registry(), ledger.clone(), Arc::new(Never)).expect("c"));
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let replay = Egress::replay(registry(), ledger.clone(), dir);
    assert_eq!(cap("x").max_in_flight, CAP_IN_FLIGHT);
    assert_eq!(cap("x").max_in_flight(1000).max_in_flight, MAX_IN_FLIGHT);

    // A at its limit is refused (typed, named, nothing sent or ledgered); B still passes.
    let held = park(&live, "a", 2);
    until(|| in_flight_for("a") == 2).await;
    let booked = ledger.0.load(Ordering::SeqCst);
    let busy = replay.send(Request::get("a", OK)).await;
    assert!(
        matches!(&busy, Err(EgressError::Busy { capability, limit: 2, global: false })
            if capability == "a"),
        "{busy:?}"
    );
    assert!(busy.expect_err("busy").is_refusal());
    assert_eq!(
        ledger.0.load(Ordering::SeqCst),
        booked,
        "refusal is not ledgered"
    );
    assert_eq!(in_flight_for("a"), 2, "a refusal holds no permit");
    let ok = replay.send(Request::get("b", OK)).await.expect("b passes");
    assert_eq!(ok.status, 200);
    assert_eq!(in_flight_for("b"), 0, "permit frees on success");

    // Timeout frees the permits.
    for h in held {
        let out = h.await.expect("task");
        assert!(matches!(out, Err(EgressError::Timeout)), "{out:?}");
    }
    assert_eq!(
        (in_flight_for("a"), in_flight()),
        (0, 0),
        "permits free on timeout"
    );

    // An error after acquire frees the permit.
    let missing = replay
        .send(Request::get("b", "https://api.nocturne.example/none"))
        .await;
    assert!(
        matches!(missing, Err(EgressError::NoFixture(_))),
        "{missing:?}"
    );
    assert_eq!(in_flight_for("b"), 0, "permit frees on error");

    // A dropped future frees its permit: aborted tasks and a cancelled await.
    let held = park(&live, "a", 2);
    until(|| in_flight_for("a") == 2).await;
    for h in held {
        h.abort();
        assert!(h.await.expect_err("aborted").is_cancelled());
    }
    assert_eq!(in_flight_for("a"), 0, "permits free on abort");
    let fut = live.send(Request::get("a", "https://api.nocturne.example/slow"));
    let cut = tokio::time::timeout(Duration::from_millis(20), fut).await;
    assert!(cut.is_err(), "the outer timeout dropped the call");
    assert_eq!(
        (in_flight_for("a"), in_flight()),
        (0, 0),
        "permit frees on drop"
    );

    // Global cap still holds: four capabilities at their share fill all 64 slots, and a
    // fifth capability under its own limit is refused by the global gate.
    assert_eq!(4 * CAP_IN_FLIGHT, MAX_IN_FLIGHT);
    let held: Vec<_> = (0..4)
        .flat_map(|i| park(&live, &format!("c{i}"), CAP_IN_FLIGHT))
        .collect();
    until(|| in_flight() == MAX_IN_FLIGHT).await;
    let busy = replay.send(Request::get("e", OK)).await;
    assert!(
        matches!(&busy, Err(EgressError::Busy { capability, limit, global: true })
            if capability == "e" && *limit == MAX_IN_FLIGHT),
        "{busy:?}"
    );
    assert_eq!(
        in_flight_for("e"),
        0,
        "a global refusal returns the capability slot"
    );
    for h in held {
        assert!(matches!(h.await.expect("task"), Err(EgressError::Timeout)));
    }
    assert_eq!(in_flight(), 0);
    replay
        .send(Request::get("e", OK))
        .await
        .expect("admits again");
}
