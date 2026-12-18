//! SEC1-E5: the process-wide in-flight cap, end to end and offline. Its own test binary,
//! so no other test shares the global gate. Live calls park forever in a resolver that
//! never answers (no socket is ever opened) until their deadline turns them into errors;
//! replay calls use the recorded fixtures.

use std::future::pending;
use std::io;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lilith_egress::{
    in_flight, Capability, Egress, EgressError, Lookup, LookupFuture, Registry, Request, ZeroCap,
    MAX_IN_FLIGHT,
};

/// A resolver that never answers: a live call holds its permit until its deadline.
#[derive(Debug)]
struct Never;

impl Lookup for Never {
    fn lookup(&self, _host: &str) -> LookupFuture {
        Box::pin(pending::<io::Result<Vec<IpAddr>>>())
    }
}

fn registry() -> Registry {
    Registry::new().with(
        Capability::new("api", &["api.nocturne.example"])
            .timeout(Duration::from_millis(300))
            .max_in_flight(MAX_IN_FLIGHT),
    )
}

fn replay() -> Egress {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    Egress::replay(registry(), Arc::new(ZeroCap), dir)
}

const OK: &str = "https://api.nocturne.example/v1/status";

#[tokio::test]
async fn past_the_cap_is_busy_and_permits_free_on_success_and_error() {
    let parked = Arc::new(
        Egress::live_with(registry(), Arc::new(ZeroCap), Arc::new(Never)).expect("client"),
    );
    let mut held = Vec::new();
    for _ in 0..MAX_IN_FLIGHT {
        let e = Arc::clone(&parked);
        held.push(tokio::spawn(async move {
            e.send(Request::get("api", "https://api.nocturne.example/slow"))
                .await
        }));
    }
    for _ in 0..1000 {
        if in_flight() == MAX_IN_FLIGHT {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert_eq!(
        in_flight(),
        MAX_IN_FLIGHT,
        "every parked call holds a permit"
    );

    // One more, on any Egress in the process: refused at once, nothing queued.
    let busy = replay().send(Request::get("api", OK)).await;
    assert!(
        matches!(busy, Err(EgressError::Busy { limit, .. }) if limit == MAX_IN_FLIGHT),
        "{busy:?}"
    );
    assert!(busy.expect_err("busy").is_refusal());
    assert_eq!(in_flight(), MAX_IN_FLIGHT, "a refused call takes no permit");

    // The parked calls end in an error (their deadline); each frees its permit.
    for h in held {
        let out = h.await.expect("task");
        assert!(matches!(out, Err(EgressError::Timeout)), "{out:?}");
    }
    assert_eq!(in_flight(), 0, "permits free on error");

    // Success frees too, and the gate admits calls again.
    for _ in 0..3 {
        let resp = replay()
            .send(Request::get("api", OK))
            .await
            .expect("replay");
        assert_eq!(resp.status, 200);
        assert_eq!(in_flight(), 0, "permits free on success");
    }
    let missing = replay()
        .send(Request::get("api", "https://api.nocturne.example/none"))
        .await;
    assert!(
        matches!(missing, Err(EgressError::NoFixture(_))),
        "{missing:?}"
    );
    assert_eq!(in_flight(), 0, "permits free on a refusal after acquire");
}
