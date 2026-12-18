//! Capability registry: each capability names the exact hosts it may reach.
//! Entries are exact hostnames (`api.nocturne.example`), optionally with a port
//! (`api.nocturne.example:8443`). A subdomain wildcard must be spelled out
//! (`*.nocturne.example`) and never matches the apex. No entry, no request.

use std::collections::HashMap;
use std::time::Duration;

/// One capability: a name, its host allowlist, limits, and its price if paid.
#[derive(Debug, Clone)]
pub struct Capability {
    pub name: String,
    pub hosts: Vec<String>,
    /// Total deadline for the whole call, every redirect hop included.
    pub timeout: Duration,
    /// Response body cap in bytes, enforced while streaming.
    pub max_bytes: u64,
    /// Cost of one call in cents. `Some` makes the call paid: it must reserve first.
    pub cost_cents: Option<u64>,
    /// Calls of this capability in flight at once; clamped to [`crate::MAX_IN_FLIGHT`].
    pub max_in_flight: usize,
}

impl Capability {
    /// A free capability with default limits (10 s, 2 MiB, [`crate::CAP_IN_FLIGHT`] in flight).
    pub fn new(name: &str, hosts: &[&str]) -> Self {
        Self {
            name: name.to_string(),
            hosts: hosts.iter().map(|h| h.to_ascii_lowercase()).collect(),
            timeout: Duration::from_secs(10),
            max_bytes: 2 * 1024 * 1024,
            cost_cents: None,
            max_in_flight: crate::CAP_IN_FLIGHT,
        }
    }

    pub fn timeout(mut self, t: Duration) -> Self {
        self.timeout = t;
        self
    }

    pub fn max_bytes(mut self, n: u64) -> Self {
        self.max_bytes = n;
        self
    }

    /// Override the in-flight share; never above the process-wide cap.
    pub fn max_in_flight(mut self, n: usize) -> Self {
        self.max_in_flight = n.min(crate::MAX_IN_FLIGHT);
        self
    }

    pub fn paid(mut self, cents: u64) -> Self {
        self.cost_cents = Some(cents);
        self
    }

    /// Does this capability allow `host` (lowercase, as in the URL) on `port`?
    /// `explicit_port` is true when the URL names a non-default port.
    pub fn allows(&self, host: &str, port: u16, explicit_port: bool) -> bool {
        let host = host.to_ascii_lowercase();
        self.hosts.iter().any(|entry| {
            let (pat, pport) = split_port(entry);
            let port_ok = match pport {
                Some(p) => p == port,
                None => !explicit_port,
            };
            port_ok && host_matches(pat, &host)
        })
    }
}

fn split_port(entry: &str) -> (&str, Option<u16>) {
    // "[::1]:443" or "host:443"; a bare v6 literal keeps its brackets.
    match entry.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && (!h.contains(':') || h.ends_with(']')) => {
            match p.parse() {
                Ok(n) => (h, Some(n)),
                Err(_) => (entry, None),
            }
        }
        _ => (entry, None),
    }
}

fn host_matches(pat: &str, host: &str) -> bool {
    match pat.strip_prefix("*.") {
        Some(suffix) => {
            host.len() > suffix.len() + 1
                && host.ends_with(suffix)
                && host.as_bytes()[host.len() - suffix.len() - 1] == b'.'
        }
        None => pat == host,
    }
}

/// Every capability the process knows. Built once at boot, read-only after.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    caps: HashMap<String, Capability>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, cap: Capability) -> Self {
        self.caps.insert(cap.name.clone(), cap);
        self
    }

    pub fn get(&self, name: &str) -> Option<&Capability> {
        self.caps.get(name)
    }
}

#[cfg(test)]
mod tests {
    use super::Capability;

    #[test]
    fn exact_wildcard_and_port() {
        let c = Capability::new(
            "mail",
            &[
                "api.nocturne.example",
                "*.cdn.nocturne.example",
                "h.nocturne.example:8443",
            ],
        );
        assert!(c.allows("api.nocturne.example", 443, false));
        assert!(c.allows("API.Nocturne.Example", 443, false));
        assert!(!c.allows("api.nocturne.example", 8443, true));
        assert!(!c.allows("evil-api.nocturne.example", 443, false));
        assert!(!c.allows("api.nocturne.example.evil.test", 443, false));
        assert!(c.allows("img.cdn.nocturne.example", 443, false));
        assert!(!c.allows("cdn.nocturne.example", 443, false));
        assert!(!c.allows("xcdn.nocturne.example", 443, false));
        assert!(c.allows("h.nocturne.example", 8443, true));
        assert!(!c.allows("h.nocturne.example", 443, false));
    }
}
