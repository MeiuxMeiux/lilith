//! SEC1-E5: one deadline for the whole call. A slow transport replays the recorded
//! `/hop/N` chain (tests/fixtures) and stalls on every hop; no network.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use super::*;
use crate::ledger::ZeroCap;

const STALL: Duration = Duration::from_millis(40);

/// Replays fixtures, but each hop takes `STALL`; logs (path, budget it was given).
struct Slow(Mode, Mutex<Vec<(String, Duration)>>);

impl Slow {
    fn new() -> Self {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        Self(Mode::Replay(dir), Mutex::default())
    }

    fn log(&self) -> Vec<(String, Duration)> {
        self.1.lock().expect("lock").clone()
    }
}

impl Hop for Slow {
    async fn hop(
        &self,
        cap: &Capability,
        req: &Request,
        url: &Url,
        left: Duration,
        sent: &mut bool,
    ) -> Result<Response, EgressError> {
        self.1
            .lock()
            .expect("lock")
            .push((url.path().to_string(), left));
        std::thread::sleep(STALL);
        Mode::hop(&self.0, cap, req, url, left, sent).await
    }
}

async fn run(timeout: Duration) -> (Result<Response, EgressError>, Vec<(String, Duration)>) {
    let cap = Capability::new("api", &["api.nocturne.example"]).timeout(timeout);
    let url = Url::parse("https://api.nocturne.example/hop/0").expect("url");
    let slow = Slow::new();
    let out = follow(
        &slow,
        &ZeroCap,
        &cap,
        Request::get("api", url.as_str()),
        url,
    )
    .await;
    (out, slow.log())
}

#[tokio::test]
async fn chain_past_the_total_deadline_times_out() {
    // Each hop alone is well inside 100 ms; three of them are not.
    let (out, log) = run(Duration::from_millis(100)).await;
    assert!(matches!(out, Err(EgressError::Timeout)), "{out:?}");
    let paths: Vec<&str> = log.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(
        paths,
        ["/hop/0", "/hop/1", "/hop/2"],
        "no hop after the deadline"
    );
}

#[tokio::test]
async fn each_hop_gets_only_what_is_left() {
    let (out, log) = run(Duration::from_secs(5)).await;
    assert!(
        matches!(out, Err(EgressError::TooManyRedirects(3))),
        "{out:?}"
    );
    assert_eq!(log.len(), 4);
    assert!(log[0].1 <= Duration::from_secs(5));
    for w in log.windows(2) {
        assert!(
            w[1].1 + STALL <= w[0].1,
            "budget must shrink by the stall: {log:?}"
        );
    }
}

#[tokio::test]
async fn zero_deadline_sends_nothing() {
    let (out, log) = run(Duration::ZERO).await;
    assert!(matches!(out, Err(EgressError::Timeout)), "{out:?}");
    assert!(log.is_empty());
}
