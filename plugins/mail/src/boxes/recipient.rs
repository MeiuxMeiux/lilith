//! Inbound routing: which address a delivery belongs to. Candidates in order: Postmark's
//! `OriginalRecipient`, then `ToFull`, `CcFull`, `BccFull`. A plus-tag (`bookings+gig`)
//! is stripped for the lookup and kept as the tag. Only the product domain routes (when
//! set, see [`super::DOMAIN_KEY`]); the first active match wins, else the catch-all.

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::Value;

/// The address a delivery routes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub address: i64,
    pub mode: String,
    /// Plus-tag of the matched recipient ('' when none or when caught by the catch-all).
    pub tag: String,
}

/// Split `local+tag@domain` into (local, tag, domain), lowercased; None if not an address.
pub fn split(addr: &str) -> Option<(String, String, String)> {
    let a = addr.trim().trim_start_matches('<').trim_end_matches('>');
    let (local, domain) = a.rsplit_once('@')?;
    if local.is_empty() || domain.is_empty() {
        return None;
    }
    let (base, tag) = local.split_once('+').unwrap_or((local, ""));
    if base.is_empty() {
        return None;
    }
    let low = |s: &str| s.to_ascii_lowercase();
    Some((low(base), low(tag), low(domain)))
}

/// Every recipient address in the payload, in routing order.
pub fn candidates(v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(s) = v["OriginalRecipient"].as_str() {
        out.push(s.to_string());
    }
    for k in ["ToFull", "CcFull", "BccFull"] {
        for r in v[k].as_array().into_iter().flatten() {
            if let Some(s) = r["Email"].as_str() {
                out.push(s.to_string());
            }
        }
    }
    out
}

/// Find the address for this delivery, or None (no match and no active catch-all).
pub fn route<H>(ctx: &Ctx<'_, H>, v: &Value) -> Result<Option<Hit>, CapError> {
    let domain: Vec<(String,)> = ctx.all(
        "SELECT value FROM mail_settings WHERE key = ?1",
        &[&super::DOMAIN_KEY],
    )?;
    let domain = domain.first().map(|r| r.0.trim().to_ascii_lowercase());
    let domain = domain.filter(|d| !d.is_empty());
    for c in candidates(v) {
        let Some((local, tag, dom)) = split(&c) else {
            continue;
        };
        if domain.as_ref().is_some_and(|d| *d != dom) {
            continue;
        }
        let rows: Vec<(i64, String)> = ctx.all(
            "SELECT id, mode FROM mail_addresses WHERE local_part = ?1 AND active = 1",
            &[&local],
        )?;
        if let Some((address, mode)) = rows.into_iter().next() {
            return Ok(Some(Hit { address, mode, tag }));
        }
    }
    let all: Vec<(i64, String)> = ctx.all(
        "SELECT id, mode FROM mail_addresses WHERE is_catch_all = 1 AND active = 1",
        &[],
    )?;
    Ok(all.into_iter().next().map(|(address, mode)| Hit {
        address,
        mode,
        tag: String::new(),
    }))
}
