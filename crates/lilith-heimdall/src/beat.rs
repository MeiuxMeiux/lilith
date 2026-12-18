//! Heartbeats: who should beat, what arrived, and what is wrong with the picture.

use std::collections::BTreeMap;

use crate::Finding;

/// Default window: a daily beater is stale after 26 hours.
pub const DEFAULT_EVERY_MS: u64 = 26 * 3_600_000;
/// Longest host name accepted in a beat; longer is refused, never truncated.
pub const MAX_HOST: usize = 64;

/// One expected beater.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub host: String,
    /// Stale after this long without a beat (0 = [`DEFAULT_EVERY_MS`]).
    pub every_ms: u64,
}

/// One received heartbeat: the host, when it arrived, and its named checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beat {
    pub host: String,
    pub at_ms: u64,
    pub checks: Vec<(String, bool)>,
}

impl Beat {
    /// A beat with a validated host name (`[a-z0-9.-]`, 1..=64, lowercased).
    pub fn new(host: &str, at_ms: u64, checks: Vec<(String, bool)>) -> Option<Self> {
        let host = host.trim().to_ascii_lowercase();
        let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-';
        if host.is_empty() || host.len() > MAX_HOST || !host.bytes().all(ok) {
            return None;
        }
        Some(Self {
            host,
            at_ms,
            checks,
        })
    }
}

/// Everything wrong at `now_ms`, in a stable order: roster hosts by name (stale,
/// never, failing), then unknown beaters by name. Only each host's newest beat counts.
pub fn assess(roster: &[Expected], beats: &[Beat], now_ms: u64) -> Vec<Finding> {
    let mut newest: BTreeMap<&str, &Beat> = BTreeMap::new();
    for b in beats {
        let e = newest.entry(b.host.as_str()).or_insert(b);
        if b.at_ms > e.at_ms {
            *e = b;
        }
    }
    let mut listed: Vec<&Expected> = roster.iter().collect();
    listed.sort_by(|a, b| a.host.cmp(&b.host));
    let mut out = Vec::new();
    for x in &listed {
        let every = if x.every_ms == 0 {
            DEFAULT_EVERY_MS
        } else {
            x.every_ms
        };
        let Some(b) = newest.get(x.host.as_str()) else {
            out.push(Finding::Never {
                host: x.host.clone(),
            });
            continue;
        };
        let age_ms = now_ms.saturating_sub(b.at_ms);
        if age_ms > every {
            out.push(Finding::Stale {
                host: x.host.clone(),
                age_ms,
            });
        }
        for (check, ok) in &b.checks {
            if !ok {
                out.push(Finding::Failing {
                    host: x.host.clone(),
                    check: check.clone(),
                });
            }
        }
    }
    for host in newest.keys() {
        if !roster.iter().any(|x| x.host == *host) {
            out.push(Finding::Unknown {
                host: (*host).to_string(),
            });
        }
    }
    out
}
