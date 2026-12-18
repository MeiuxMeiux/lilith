//! Test doubles: a counting last hop, an in-memory audit sink, a counting ledger.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use lilith_egress::{Ledger, LedgerRefusal, Request, Reservation};
use lilith_kernel::plugins::ports::{EgressHttp, Wire, WireFuture};
use lilith_sdk::caps::AuditSink;

/// What reached the wire (after the secret swap): url, plain headers, secret ref names.
#[derive(Debug, Clone)]
pub struct Seen {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub secret_refs: Vec<String>,
    pub body: Vec<u8>,
}

/// Counts every request handed to `lilith-egress` (replay mode), then forwards it.
pub struct Recorder {
    pub inner: EgressHttp,
    pub seen: Mutex<Vec<Seen>>,
}

impl Wire for Recorder {
    fn wire(&self, req: Request) -> WireFuture<'_> {
        let seen = Seen {
            url: req.url.clone(),
            headers: req.headers.clone(),
            secret_refs: req.secrets().iter().map(|s| s.marker()).collect(),
            body: req.body.clone().unwrap_or_default(),
        };
        self.seen.lock().unwrap().push(seen);
        Box::pin(async move { self.inner.wire(req).await })
    }
}

/// Audit rows kept in memory.
#[derive(Default)]
pub struct VecAudit(pub Mutex<Vec<String>>);

impl AuditSink for VecAudit {
    fn append(&self, actor: &str, action: &str, target: &str, data: &str) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .push(format!("{actor}|{action}|{target}|{data}"));
        Ok(())
    }
}

/// A test ledger that grants every reservation and counts them (the shipped default,
/// `ZeroCap`, refuses every paid call).
#[derive(Debug, Default)]
pub struct Granting {
    pub reserved: AtomicU64,
    pub settled_unsent: AtomicU64,
}

impl Ledger for Granting {
    fn reserve(&self, capability: &str, cents: u64) -> Result<Reservation, LedgerRefusal> {
        let n = self.reserved.fetch_add(1, Ordering::SeqCst);
        Ok(Reservation {
            id: format!("{capability}-{n}"),
            cents,
        })
    }
    fn settle(&self, _r: Reservation, sent: bool) {
        if !sent {
            self.settled_unsent.fetch_add(1, Ordering::SeqCst);
        }
    }
}
