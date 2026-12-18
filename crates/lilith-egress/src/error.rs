//! Egress errors. Every refusal is typed so callers (and the audit log) can tell
//! a policy denial from a network failure.

use std::net::IpAddr;

#[derive(Debug, thiserror::Error)]
pub enum EgressError {
    #[error("unknown capability {0:?}")]
    UnknownCapability(String),
    #[error("bad url: {0}")]
    BadUrl(String),
    #[error("scheme {0:?} refused: https only")]
    Scheme(String),
    #[error("host {host:?} is not on the {capability:?} allowlist")]
    OffList { capability: String, host: String },
    #[error("address {0} refused: private, loopback, link-local or reserved")]
    Blocked(IpAddr),
    #[error("host {0:?} resolved to no usable address")]
    NoAddress(String),
    #[error("too many redirects (max {0})")]
    TooManyRedirects(usize),
    #[error("redirect without a usable Location header")]
    BadRedirect,
    #[error("response larger than {0} bytes")]
    TooLarge(u64),
    #[error("ledger refused: {0}")]
    Ledger(String),
    #[error("no recorded fixture for {0}")]
    NoFixture(String),
    #[error("fixture: {0}")]
    Fixture(String),
    #[error("timed out")]
    Timeout,
    /// An in-flight cap is full: the capability's own (`global` false) or the process-wide
    /// one (`global` true). Nothing was sent or ledgered.
    #[error("busy: {limit} outbound calls already in flight ({scope}, capability {capability:?})", scope = if *global { "process-wide" } else { "per capability" })]
    Busy {
        capability: String,
        limit: usize,
        global: bool,
    },
    #[error("network: {0}")]
    Network(String),
}

impl EgressError {
    /// True for policy refusals (the request never left, or was cut by a guard).
    pub fn is_refusal(&self) -> bool {
        !matches!(self, Self::Network(_) | Self::Timeout | Self::Fixture(_))
    }

    /// Classify a reqwest error, surfacing a guard refusal from the resolver if present.
    pub(crate) fn from_reqwest(e: reqwest::Error) -> Self {
        let mut src: Option<&(dyn std::error::Error + 'static)> = Some(&e);
        while let Some(s) = src {
            if let Some(g) = s.downcast_ref::<crate::resolve::Refused>() {
                return match g {
                    crate::resolve::Refused::Blocked(ip) => Self::Blocked(*ip),
                    crate::resolve::Refused::Empty(h) => Self::NoAddress(h.clone()),
                };
            }
            src = s.source();
        }
        if e.is_timeout() {
            Self::Timeout
        } else {
            Self::Network(e.to_string())
        }
    }
}
