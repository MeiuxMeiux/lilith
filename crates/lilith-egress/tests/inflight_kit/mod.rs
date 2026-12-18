//! Shared kit for tests/inflight_cap.rs: a resolver that never answers (no socket is
//! opened), a counting ledger, the capabilities, and helpers to park calls.

use std::future::pending;
use std::io;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use lilith_egress::{
    Capability, Egress, EgressError, Ledger, LedgerRefusal, Lookup, LookupFuture, Registry,
    Request, Reservation,
};
use tokio::task::JoinHandle;

#[derive(Debug)]
pub struct Never;

impl Lookup for Never {
    fn lookup(&self, _host: &str) -> LookupFuture {
        Box::pin(pending::<io::Result<Vec<IpAddr>>>())
    }
}

/// Approves every reservation and counts them.
#[derive(Debug, Default)]
pub struct Count(pub AtomicUsize);

impl Ledger for Count {
    fn reserve(&self, cap: &str, cents: u64) -> Result<Reservation, LedgerRefusal> {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Reservation {
            id: format!("{cap}-{n}"),
            cents,
        })
    }
    fn settle(&self, _r: Reservation, _sent: bool) {}
}

pub const HOST: &[&str] = &["api.nocturne.example"];
pub const OK: &str = "https://api.nocturne.example/v1/status";

pub fn cap(name: &str) -> Capability {
    Capability::new(name, HOST).timeout(Duration::from_millis(300))
}

pub fn registry() -> Registry {
    let mut r = Registry::new()
        .with(cap("a").max_in_flight(2).paid(1))
        .with(cap("b"))
        .with(cap("e"));
    for i in 0..4 {
        r = r.with(cap(&format!("c{i}")));
    }
    r
}

pub fn park(e: &Arc<Egress>, name: &str, n: usize) -> Vec<JoinHandle<Result<(), EgressError>>> {
    (0..n)
        .map(|_| {
            let (e, name) = (Arc::clone(e), name.to_string());
            tokio::spawn(async move {
                e.send(Request::get(&name, "https://api.nocturne.example/slow"))
                    .await
                    .map(|_| ())
            })
        })
        .collect()
}

pub async fn until(f: impl Fn() -> bool) {
    for _ in 0..2000 {
        if f() {
            return;
        }
        tokio::task::yield_now().await;
    }
    assert!(f(), "condition never held");
}
