//! Provider bucket-name rules (the strict intersection of R2, GCS and S3 rules).

use super::{NamingError, Result};

/// Minimum and maximum bucket-name length.
pub const MIN_LEN: usize = 3;
pub const MAX_LEN: usize = 63;

/// The rule a name failed. Checked in declaration order; the first failure wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Length must be 3..=63.
    Length,
    /// Must not look like an IPv4 address (checked before charset, dots included).
    IpShape,
    /// No dots (they break TLS on virtual-hosted URLs).
    Dots,
    /// Only `[a-z0-9-]`.
    Charset,
    /// Must not start with `-`.
    LeadingDash,
    /// Must not end with `-`.
    TrailingDash,
    /// No `--` (reserved shapes such as `xn--`).
    DoubleDash,
}

impl std::fmt::Display for Rule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Rule::Length => "length must be 3 to 63 characters",
            Rule::IpShape => "must not be shaped like an IP address",
            Rule::Dots => "must not contain dots",
            Rule::Charset => "only lowercase a-z, 0-9 and '-' are allowed",
            Rule::LeadingDash => "must not start with '-'",
            Rule::TrailingDash => "must not end with '-'",
            Rule::DoubleDash => "must not contain '--'",
        })
    }
}

fn ip_shaped(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Which rule `name` breaks, if any.
pub fn check(name: &str) -> Option<Rule> {
    let len = name.chars().count();
    if !(MIN_LEN..=MAX_LEN).contains(&len) {
        return Some(Rule::Length);
    }
    if ip_shaped(name) {
        return Some(Rule::IpShape);
    }
    if name.contains('.') {
        return Some(Rule::Dots);
    }
    if !name
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Some(Rule::Charset);
    }
    if name.starts_with('-') {
        return Some(Rule::LeadingDash);
    }
    if name.ends_with('-') {
        return Some(Rule::TrailingDash);
    }
    if name.contains("--") {
        return Some(Rule::DoubleDash);
    }
    None
}

/// Validate a full bucket name.
pub fn validate_bucket(name: &str) -> Result<()> {
    match check(name) {
        Some(rule) => Err(NamingError::Invalid {
            name: name.to_owned(),
            rule,
        }),
        None => Ok(()),
    }
}

/// Derive the bucket prefix from a product name: ASCII-lowercased, otherwise unchanged
/// (no silent rewriting), so `Nocturne` becomes `nocturne` and `noc turne` is rejected.
/// The prefix itself must pass every rule except a length that the suffix supplies.
pub fn product_slug(product: &str) -> Result<String> {
    let slug = product.to_ascii_lowercase();
    match check(&slug) {
        Some(Rule::Length) if !slug.is_empty() && slug.chars().count() < MIN_LEN => Ok(slug),
        Some(rule) => Err(NamingError::Invalid {
            name: product.to_owned(),
            rule,
        }),
        None => Ok(slug),
    }
}
