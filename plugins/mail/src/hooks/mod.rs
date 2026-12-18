//! Postmark webhooks and inbound mail (card M8-02).
//!
//! Routes (under `/p/mail`): `POST /hooks/<secret>/events` (bounce, complaint, delivery)
//! and `POST /hooks/<secret>/inbound`. The secret is random, generated once by
//! [`secret::create`] and shown once; only its hash is stored. A wrong or missing secret,
//! an unknown kind and a non-POST all get the same empty 404 the router gives any
//! unknown path. The secret is checked (a body-less [`Kind::Probe`]) before the rate window
//! is charged or any body is read; bodies are capped ([`BODY_CAP`]) and rate limited.
//!
//! Routes get no capability `Ctx`, so the host wires the store side:
//! `Mail::default().with_hooks(move |call| hooks::handle(&ctx, &sealer, &call, now))`.
//! Unwired, every hook answers 404 (inert).

pub mod events;
pub mod inbound;
mod route;
pub mod secret;
pub mod strip;
pub mod suppress;

use std::sync::Arc;

use lilith_sdk::caps::{CapError, Ctx};

use crate::lists::Sealer;

pub use route::{router, Window};

/// Largest accepted event hook body (bytes); bigger gets 413 before any parsing.
pub const BODY_CAP: usize = 512 * 1024;
/// Largest accepted inbound body (16 MB: base64 attachments plus the text parts).
pub const INBOUND_CAP: usize = 16 * 1024 * 1024;

/// Which hook was called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Events,
    Inbound,
    /// Secret check only, empty body: the route asks this before it charges the rate
    /// window or reads a byte of body. Never parsed from a path.
    Probe,
}

impl Kind {
    /// Body cap for this hook.
    pub fn cap(self) -> usize {
        match self {
            Self::Events => BODY_CAP,
            Self::Inbound => INBOUND_CAP,
            Self::Probe => 0,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "events" => Some(Self::Events),
            "inbound" => Some(Self::Inbound),
            _ => None,
        }
    }
}

/// One hook request, as the route hands it to the host runner.
#[derive(Clone, PartialEq, Eq)]
pub struct Call {
    pub secret: String,
    pub kind: Kind,
    pub body: Vec<u8>,
}

impl std::fmt::Debug for Call {
    // The path secret is never printed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Call")
            .field("kind", &self.kind)
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// What the route answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Accepted,
    NotFound,
    BadRequest,
    Failed,
}

/// Host-side runner: verifies and applies one call (normally via [`handle`]).
pub type Runner = Arc<dyn Fn(Call) -> Reply + Send + Sync>;

/// Verify the secret, then apply the call through `ctx`. A store error is `Failed`
/// (Postmark retries); a wrong secret is `NotFound` before the body is parsed.
/// Suppressions are sealed with `s` (see [`crate::addr`]).
pub fn handle<H>(ctx: &Ctx<'_, H>, s: &dyn Sealer, call: &Call, now_ms: i64) -> Reply {
    apply(ctx, s, call, now_ms).unwrap_or(Reply::Failed)
}

fn apply<H>(ctx: &Ctx<'_, H>, s: &dyn Sealer, call: &Call, now_ms: i64) -> Result<Reply, CapError> {
    if !secret::verify(ctx, &call.secret)? {
        return Ok(Reply::NotFound);
    }
    if call.kind == Kind::Probe {
        return Ok(Reply::Accepted);
    }
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&call.body) else {
        return Ok(Reply::BadRequest);
    };
    match call.kind {
        Kind::Events => events::apply(ctx, s, &v, now_ms),
        Kind::Inbound => inbound::store(ctx, &v, now_ms),
        Kind::Probe => Ok(Reply::Accepted),
    }
}
