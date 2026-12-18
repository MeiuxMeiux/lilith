//! DNS with the guard built in. The resolver vets every answer and hands the client
//! only the vetted addresses, so the connect uses exactly the IPs that were checked
//! (no second lookup, no rebinding window). One bad answer refuses the whole name.

use std::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use crate::guard::is_blocked;

/// Boxed future returned by [`Lookup::lookup`].
pub type LookupFuture = Pin<Box<dyn Future<Output = io::Result<Vec<IpAddr>>> + Send>>;

/// Name lookup. The system resolver is the default; tests inject a fixed table.
pub trait Lookup: Send + Sync + std::fmt::Debug {
    fn lookup(&self, host: &str) -> LookupFuture;
}

/// The OS resolver via tokio.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemLookup;

impl Lookup for SystemLookup {
    fn lookup(&self, host: &str) -> LookupFuture {
        let target = format!("{host}:0");
        Box::pin(async move {
            Ok(tokio::net::lookup_host(target)
                .await?
                .map(|a| a.ip())
                .collect())
        })
    }
}

/// A guard refusal raised inside the resolver; surfaced as `EgressError` by the client.
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    #[error("address {0} refused by the egress guard")]
    Blocked(IpAddr),
    #[error("{0} resolved to no address")]
    Empty(String),
}

/// Check one answer set: all must be public, and there must be at least one.
pub fn vet(host: &str, ips: &[IpAddr]) -> Result<(), Refused> {
    if let Some(bad) = ips.iter().find(|ip| is_blocked(**ip)) {
        return Err(Refused::Blocked(*bad));
    }
    if ips.is_empty() {
        return Err(Refused::Empty(host.to_string()));
    }
    Ok(())
}

/// Adapter plugged into reqwest as its only resolver.
#[derive(Debug, Clone)]
pub(crate) struct Guarded(pub Arc<dyn Lookup>);

impl Resolve for Guarded {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        let fut = self.0.lookup(&host);
        Box::pin(async move {
            let ips = fut.await?;
            vet(&host, &ips)?;
            let addrs: Addrs = Box::new(ips.into_iter().map(|ip| SocketAddr::new(ip, 0)));
            Ok(addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vet_refuses_mixed_answers() {
        let good: IpAddr = "8.8.8.8".parse().expect("ip");
        let bad: IpAddr = "10.0.0.7".parse().expect("ip");
        assert!(vet("n", &[good]).is_ok());
        assert!(matches!(vet("n", &[good, bad]), Err(Refused::Blocked(ip)) if ip == bad));
        assert!(matches!(vet("n", &[]), Err(Refused::Empty(_))));
    }
}
