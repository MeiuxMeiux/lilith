//! Manual redirect following. Every hop is re-checked against the capability, and for a
//! paid capability every hop is its own ledger unit: reserve before the hop leaves,
//! settle by that hop's own `sent`. A refused reservation stops the chain (nothing sent).
//! One deadline (`cap.timeout`) covers the whole call: each hop gets only what is left,
//! and a chain that runs out fails with `Timeout` before the next hop leaves.

use std::future::Future;
use std::time::{Duration, Instant};

use reqwest::{Method, Url};

use crate::check::check;
use crate::error::EgressError;
use crate::ledger::{Ledger, Reservation};
use crate::mode::Mode;
use crate::policy::Capability;
use crate::transport::{Request, Response};
use crate::MAX_REDIRECTS;

/// One hop on some transport, bounded by `left`; sets `sent` once bytes may have left.
pub(crate) trait Hop {
    fn hop(
        &self,
        cap: &Capability,
        req: &Request,
        url: &Url,
        left: Duration,
        sent: &mut bool,
    ) -> impl Future<Output = Result<Response, EgressError>>;
}

impl Hop for Mode {
    async fn hop(
        &self,
        cap: &Capability,
        req: &Request,
        url: &Url,
        left: Duration,
        sent: &mut bool,
    ) -> Result<Response, EgressError> {
        Mode::hop(self, cap, req, url, left, sent).await
    }
}

/// Reserve one hop of a paid capability; free capabilities reserve nothing.
fn reserve(ledger: &dyn Ledger, cap: &Capability) -> Result<Option<Reservation>, EgressError> {
    match cap.cost_cents {
        Some(c) => ledger
            .reserve(&cap.name, c)
            .map(Some)
            .map_err(|r| EgressError::Ledger(r.0)),
        None => Ok(None),
    }
}

/// Send `req` to `url` (already checked), following up to [`MAX_REDIRECTS`] redirects,
/// all within one `cap.timeout` deadline.
pub(crate) async fn follow(
    hop: &impl Hop,
    ledger: &dyn Ledger,
    cap: &Capability,
    mut req: Request,
    mut url: Url,
) -> Result<Response, EgressError> {
    let deadline = Instant::now() + cap.timeout;
    for n in 0..=MAX_REDIRECTS {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(EgressError::Timeout);
        }
        let reservation = reserve(ledger, cap)?;
        let mut sent = false;
        let out = hop.hop(cap, &req, &url, left, &mut sent).await;
        if let Some(r) = reservation {
            ledger.settle(r, sent);
        }
        let resp = out?;
        if !matches!(resp.status, 301 | 302 | 303 | 307 | 308) {
            return Ok(resp);
        }
        if n == MAX_REDIRECTS {
            break;
        }
        let loc = resp.header("location").ok_or(EgressError::BadRedirect)?;
        let next = url.join(loc).map_err(|_| EgressError::BadRedirect)?;
        check(cap, &next)?;
        if next.host_str() != url.host_str()
            || next.port_or_known_default() != url.port_or_known_default()
        {
            let secret = ["authorization", "cookie", "proxy-authorization"];
            req.headers
                .retain(|(k, _)| !secret.contains(&k.to_ascii_lowercase().as_str()));
            req.drop_secrets();
        }
        if matches!(resp.status, 301..=303) && req.method != Method::HEAD {
            req.method = Method::GET;
            req.drop_body();
        }
        url = next;
    }
    Err(EgressError::TooManyRedirects(MAX_REDIRECTS))
}

#[cfg(test)]
#[path = "follow_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "deadline_tests.rs"]
mod deadline_tests;
