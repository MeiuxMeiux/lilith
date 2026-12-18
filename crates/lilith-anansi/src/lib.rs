//! lilith-anansi: bot protection for public forms (card W3-06, phase 1). Anansi judges
//! requests from strangers only; signed-in abuse is moderation, not ours.
//!
//! One axum layer ([`Anansi::apply`]) reads a [`Policy`] per route (a `policy.toml`
//! shape, see [`PolicySet::from_toml`]) and runs the steps in a fixed order:
//!
//! 1. size cap (413),
//! 2. honeypot,
//! 3. signed time token (kernel `FormGuard`) + single-use nonce (kernel `Pow`, 0 bits),
//! 4. proof of work (off, or N bits; kernel `Pow`),
//! 5. rate: per client IP, per subnet, global (kernel `Buckets`; 429 + `Retry-After`),
//! 6. score ([`score`]),
//! 7. outcome: [`Verdict::Ham`] and [`Verdict::Suspect`] reach the handler (the verdict
//!    is a request extension); [`Verdict::Spam`] is held in `held_submissions`, never
//!    dropped; [`Verdict::Tarpit`] (a trap fired) is a silent reject.
//!
//! Spam and silent rejects answer a fake success: the policy's success body, and every
//! answer on a guarded route is padded to the policy's `pad_ms`, so a bot cannot tell a
//! reject from an accept by shape or timing.
//!
//! The client IP comes from the TCP peer; `X-Forwarded-For` is read only when the peer is
//! a trusted proxy ([`Proxies`]). Raw IPs are never stored: every bucket key is a salted
//! hash (kernel `Salt`). No outbound HTTP, no paid calls.

mod client;
mod guard;
mod held;
mod layer;
mod policy;
mod route;
mod rules;
mod score;

pub use client::{subnet_of, Proxies};
pub use guard::{Anansi, Outcome};
pub use held::{migrations, Held, HeldRow, PLUGIN};
pub use policy::{Kind, Policy, PolicySet};
pub use route::Tokens;
pub use rules::{Bucket, RatePolicy, ScorePolicy};
pub use score::{score, Scored};

/// What Anansi decided about one submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Looks human: passed to the handler.
    Ham,
    /// Borderline: passed to the handler, which may queue it for review.
    Suspect,
    /// Scored as spam: held for review, answered with a fake success.
    Spam,
    /// A trap fired (honeypot, bad or replayed token, failed proof of work): fake success.
    Tarpit,
}

impl Verdict {
    /// Stable lowercase name, as stored in `held_submissions.verdict`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ham => "ham",
            Self::Suspect => "suspect",
            Self::Spam => "spam",
            Self::Tarpit => "tarpit",
        }
    }
}

/// Errors building Anansi.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The policy file did not parse.
    #[error("policy: {0}")]
    Policy(#[from] toml::de::Error),
    /// A trusted-proxy entry is not `ip` or `ip/prefix`.
    #[error("bad proxy range: {0}")]
    Proxy(String),
    /// The held store failed.
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
}
