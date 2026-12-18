//! The URL rule for destinations and provider base URLs: `https` only, a host name
//! (no IP literal, no `localhost`, no internal-only suffix), no user or password, no
//! private address, at most [`MAX_LEN`] bytes. DNS answers are re-checked by egress at
//! connect time; this is the early, explainable refusal.

use std::net::IpAddr;

use url::{Host, Url};

use crate::{Error, Result};

/// Longest URL accepted.
pub const MAX_LEN: usize = 2048;
/// Host suffixes that never name a public site.
const INTERNAL: &[&str] = &[
    "localhost",
    ".localhost",
    ".local",
    ".internal",
    ".lan",
    ".home",
    ".corp",
    ".arpa",
];

/// The parsed URL when it passes, else why not.
pub fn check(raw: &str) -> Result<Url> {
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > MAX_LEN || raw.chars().any(char::is_control) {
        return Err(Error::Bad("url length or characters"));
    }
    let u = Url::parse(raw).map_err(|_| Error::Bad("not a full url"))?;
    if u.scheme() != "https" {
        return Err(Error::Bad("url must start with https://"));
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err(Error::Bad("url may not carry a user or password"));
    }
    if u.port().is_some() {
        return Err(Error::Bad("url may not name a port"));
    }
    match u.host() {
        Some(Host::Domain(d)) if public_name(d) => Ok(u),
        Some(Host::Ipv4(ip)) if lilith_egress::guard::is_blocked(IpAddr::V4(ip)) => {
            Err(Error::Bad("private address"))
        }
        Some(Host::Ipv6(ip)) if lilith_egress::guard::is_blocked(IpAddr::V6(ip)) => {
            Err(Error::Bad("private address"))
        }
        Some(Host::Ipv4(_) | Host::Ipv6(_)) => Err(Error::Bad("use a host name, not an address")),
        _ => Err(Error::Bad("private or internal host")),
    }
}

/// A dotted name whose suffix is not internal-only.
fn public_name(d: &str) -> bool {
    let d = d.trim_end_matches('.').to_ascii_lowercase();
    d.contains('.')
        && !INTERNAL
            .iter()
            .any(|s| d == s.trim_start_matches('.') || d.ends_with(s))
}
