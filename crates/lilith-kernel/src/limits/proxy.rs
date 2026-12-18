//! The trusted-proxy rule, the one `X-Forwarded-For` parser (kernel limiter and Anansi):
//! the client is the TCP peer, unless the peer is a trusted proxy, in which case
//! `X-Forwarded-For` is walked right to left and the first hop that is not itself a
//! trusted proxy is the client. A forged header from anyone else is ignored. An
//! unreadable hop stops the walk at the last proxy (fails closed). Empty = peer only.

use std::net::IpAddr;

/// A trusted-proxy entry that is not `ip` or `ip/prefix`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("bad proxy range: {0}")]
pub struct BadProxy(pub String);

/// Trusted proxy ranges.
#[derive(Debug, Clone, Default)]
pub struct Proxies(Vec<(IpAddr, u8)>);

impl Proxies {
    /// Parse `ip` or `ip/prefix` entries.
    pub fn parse(list: &[String]) -> Result<Self, BadProxy> {
        let mut out = Vec::with_capacity(list.len());
        for raw in list {
            let bad = || BadProxy(raw.clone());
            let (ip, len) = match raw.split_once('/') {
                Some((ip, len)) => (ip, Some(len.parse::<u8>().map_err(|_| bad())?)),
                None => (raw.as_str(), None),
            };
            let ip: IpAddr = ip.trim().parse().map_err(|_| bad())?;
            let ip = ip.to_canonical();
            let max = if ip.is_ipv4() { 32 } else { 128 };
            let len = len.unwrap_or(max);
            if len > max {
                return Err(bad());
            }
            out.push((ip, len));
        }
        Ok(Self(out))
    }

    /// True when `ip` is inside a trusted range.
    pub fn trusts(&self, ip: IpAddr) -> bool {
        let ip = ip.to_canonical();
        self.0.iter().any(|&(net, len)| within(ip, net, len))
    }

    /// The client address for a request from `peer` carrying `forwarded`
    /// (the raw `X-Forwarded-For` value, if any).
    pub fn client(&self, peer: IpAddr, forwarded: Option<&str>) -> IpAddr {
        let mut client = peer.to_canonical();
        if !self.trusts(client) {
            return client;
        }
        let Some(list) = forwarded else {
            return client;
        };
        for hop in list.rsplit(',') {
            let Ok(ip) = hop.trim().parse::<IpAddr>() else {
                return client;
            };
            client = ip.to_canonical();
            if !self.trusts(client) {
                return client;
            }
        }
        client
    }
}

fn within(ip: IpAddr, net: IpAddr, len: u8) -> bool {
    match (ip, net) {
        (IpAddr::V4(a), IpAddr::V4(b)) => {
            let m = u32::MAX.checked_shl(32 - u32::from(len)).unwrap_or(0);
            u32::from(a) & m == u32::from(b) & m
        }
        (IpAddr::V6(a), IpAddr::V6(b)) => {
            let m = u128::MAX.checked_shl(128 - u32::from(len)).unwrap_or(0);
            u128::from(a) & m == u128::from(b) & m
        }
        _ => false,
    }
}

/// Every `X-Forwarded-For` line joined in order (RFC 9110 list semantics), so a hop a
/// proxy appended on its own line is never skipped. A non-UTF-8 line becomes an
/// unreadable hop, which stops the walk there. `None` when the header is absent.
#[cfg(feature = "server")]
pub fn forwarded(headers: &axum::http::HeaderMap) -> Option<String> {
    let lines: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .map(|v| v.to_str().unwrap_or("?"))
        .collect();
    (!lines.is_empty()).then(|| lines.join(","))
}
