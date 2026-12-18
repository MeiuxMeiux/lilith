//! The choke point: capability check and address guard, then manual redirect following
//! (each hop re-checked and, for paid capabilities, reserved) over live, replay or record.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use reqwest::Url;

use crate::check::check;
use crate::error::EgressError;
use crate::follow::follow;
use crate::inflight;
use crate::ledger::Ledger;
use crate::mode::{client, Mode};
use crate::policy::Registry;
use crate::resolve::{Lookup, SystemLookup};
use crate::transport::{Request, Response};

/// The one outbound HTTP client of the workspace. Cheap to share behind an `Arc`.
#[derive(Debug)]
pub struct Egress {
    registry: Registry,
    ledger: Arc<dyn Ledger>,
    mode: Mode,
    /// Calls to [`Egress::send`] so far, refused ones too (the no-outbound proof reads it).
    asked: AtomicU64,
}

impl Egress {
    /// Live mode with the system resolver.
    pub fn live(registry: Registry, ledger: Arc<dyn Ledger>) -> Result<Self, EgressError> {
        Self::live_with(registry, ledger, Arc::new(SystemLookup))
    }

    /// Live mode with a caller-supplied resolver (tests inject a fixed table).
    pub fn live_with(
        registry: Registry,
        ledger: Arc<dyn Ledger>,
        lookup: Arc<dyn Lookup>,
    ) -> Result<Self, EgressError> {
        Ok(Self {
            registry,
            ledger,
            mode: Mode::Live(client(lookup)?),
            asked: AtomicU64::new(0),
        })
    }

    /// Replay mode: every response is read from fixtures in `dir`; no network at all.
    pub fn replay(registry: Registry, ledger: Arc<dyn Ledger>, dir: PathBuf) -> Self {
        Self {
            registry,
            ledger,
            mode: Mode::Replay(dir),
            asked: AtomicU64::new(0),
        }
    }

    /// Record mode: live, and each hop is saved as a new fixture in `dir`.
    pub fn record(
        registry: Registry,
        ledger: Arc<dyn Ledger>,
        dir: PathBuf,
    ) -> Result<Self, EgressError> {
        let c = client(Arc::new(SystemLookup))?;
        Ok(Self {
            registry,
            ledger,
            mode: Mode::Record(c, dir),
            asked: AtomicU64::new(0),
        })
    }

    /// Send `req` under its capability. Paid capabilities reserve each hop before it leaves.
    /// Past the capability's `max_in_flight` or [`crate::MAX_IN_FLIGHT`] calls in flight
    /// process-wide, refuses with `Busy` naming the capability; nothing sent or ledgered.
    /// How many times [`Egress::send`] was called on this instance (attempts, not hops).
    pub fn asked(&self) -> u64 {
        self.asked.load(Ordering::Relaxed)
    }

    pub async fn send(&self, req: Request) -> Result<Response, EgressError> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        let cap = self
            .registry
            .get(&req.capability)
            .ok_or_else(|| EgressError::UnknownCapability(req.capability.clone()))?;
        let _permit = inflight::try_acquire(&cap.name, cap.max_in_flight)?;
        let url = Url::parse(&req.url).map_err(|e| EgressError::BadUrl(e.to_string()))?;
        check(cap, &url)?;
        follow(&self.mode, self.ledger.as_ref(), cap, req, url).await
    }
}
