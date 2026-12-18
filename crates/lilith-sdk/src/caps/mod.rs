//! Capability enforcement (card P4-03): a plugin gets a [`Ctx`] that can reach only what
//! its manifest declares. Every denial is a typed [`Denied`] and one audit row.
//!
//! - Tables: every statement passes [`crate::owned::check`] (own `<id>_` tables only) and
//!   must start with `SELECT`/`INSERT`/`UPDATE`/`DELETE`/`REPLACE`/`WITH`; schema changes
//!   go through migrations. The store guard still applies underneath.
//! - Secrets: names in `secrets = [..]` only. The [`SecretPort`] yields an opaque handle
//!   (the vault's `SecretHandle`); no port or `Ctx` method returns plaintext.
//! - Egress: the request's capability must be declared and its URL host listed under
//!   `[egress]` for it (or declared as `egress:<host>`). The host's [`EgressPort`] is
//!   `lilith-egress`, which re-checks its own policy; plugins never get raw HTTP.
//! - Buckets: `storage:<bucket>` capabilities only, through [`BucketPort`] (no list).
//! - Sealing: `seal:<purpose>` capabilities only, through [`SealPort`] ([`Ctx::seal`]):
//!   keys derived per plugin + purpose inside the vault; a plugin never holds one.
//!
//! The sdk holds traits only; the host wires vault, egress, storage and audit in.
//! No capability reads secret plaintext, manages passkeys or raises a budget: such
//! capability names are refused when grants are built ([`FORBIDDEN`]).

#[cfg(feature = "store")]
mod bound;
#[cfg(feature = "store")]
mod bucket;
#[cfg(feature = "store")]
mod ctx;
#[cfg(feature = "store")]
mod dry;
mod grants;
mod ports;
#[cfg(feature = "store")]
mod seal;
#[cfg(all(test, feature = "store"))]
mod tests;
#[cfg(all(test, feature = "store"))]
mod tests_allow;
#[cfg(all(test, feature = "store"))]
pub(crate) mod tests_authz;
#[cfg(all(test, feature = "store"))]
mod tests_bound;
#[cfg(all(test, feature = "store"))]
mod tests_deny;
#[cfg(all(test, feature = "store"))]
mod tests_ports;
#[cfg(all(test, feature = "store"))]
mod tests_seal;

#[cfg(feature = "store")]
pub use bound::Deferred;
#[cfg(feature = "store")]
pub use bucket::Bucket;
#[cfg(feature = "store")]
pub use ctx::Ctx;
#[cfg(feature = "store")]
pub use dry::{Intent, Intents};
pub use grants::{Grants, FORBIDDEN};
pub use ports::{AuditSink, BucketPort, EgressPort, HttpFuture, HttpRequest, HttpResponse};
pub use ports::{Ports, SealPort, SecretPort};
#[cfg(feature = "store")]
pub use seal::Seal;

/// Audit action written for every denial.
pub const DENIED_ACTION: &str = "plugin.cap.denied";

/// What a plugin reached for without a grant.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Denied {
    #[error("table access refused: {0}")]
    Table(String),
    #[error("statement kind {0} is not allowed at runtime")]
    Statement(String),
    #[error("secret {0} is not declared")]
    Secret(String),
    #[error("host {host} is not listed for capability {capability}")]
    Host { capability: String, host: String },
    #[error("capability {0} is not declared")]
    Capability(String),
    #[error("bucket {0} is not declared")]
    Bucket(String),
    #[error("seal purpose {0} is not declared")]
    Seal(String),
    #[error("capability {0} can never be granted to a plugin")]
    Forbidden(String),
}

impl Denied {
    /// Short kind and target for the audit row.
    #[cfg(feature = "store")]
    fn kind_target(&self) -> (&'static str, String) {
        match self {
            Denied::Table(r) => ("table", r.clone()),
            Denied::Statement(w) => ("statement", w.clone()),
            Denied::Secret(n) => ("secret", n.clone()),
            Denied::Host { host, .. } => ("host", host.clone()),
            Denied::Capability(c) => ("capability", c.clone()),
            Denied::Bucket(b) => ("bucket", b.clone()),
            Denied::Seal(p) => ("seal", p.clone()),
            Denied::Forbidden(c) => ("forbidden", c.clone()),
        }
    }
}

/// A capability call failed.
#[derive(Debug, thiserror::Error)]
pub enum CapError {
    /// Refused by policy; an audit row was written.
    #[error("plugin {plugin}: {denied}")]
    Denied { plugin: String, denied: Denied },
    /// Refused by policy, and the audit append failed too (still refused).
    #[error("plugin {plugin}: {denied} (audit failed: {audit})")]
    Unaudited {
        plugin: String,
        denied: Denied,
        audit: String,
    },
    #[cfg(feature = "store")]
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    /// The host port (vault, egress, storage) failed after the grant check passed.
    #[error("backend: {0}")]
    Backend(String),
    #[cfg(feature = "store")]
    #[error("dry run: {0} recorded, not sent")]
    DryRun(Intent),
}

impl CapError {
    /// The policy denial, if this is one.
    pub fn denied(&self) -> Option<&Denied> {
        match self {
            CapError::Denied { denied, .. } | CapError::Unaudited { denied, .. } => Some(denied),
            _ => None,
        }
    }
}

#[cfg(feature = "store")]
/// JSON string literal (quotes, backslashes and control characters escaped).
pub(crate) fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
