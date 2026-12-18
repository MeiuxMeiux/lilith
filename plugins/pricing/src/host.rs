//! The host port: who is calling (session + CSRF from the head), live RBAC checks, the
//! quote rate limiter and the clock. The plugin never reads sessions or tokens itself.

use axum::extract::Request;
use axum::http::HeaderMap;

/// The permission that edits the book (declared in plugin.toml; admin, owner `*`).
pub const EDIT_PERM: &str = "pricing.edit";

/// The signed-in caller, resolved by the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: String,
    pub csrf_ok: bool,
}

/// Host services for the routes.
pub trait Host: Send + Sync {
    /// The signed-in member, `None` without a live session.
    fn who(&self, head: &HeaderMap) -> Option<Caller>;
    /// Does `member` hold `perm` right now (RBAC read live, never a token)?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// Take one quote token for this request; `Err(ms)` until the next one is free.
    fn throttle(&self, req: &Request) -> Result<(), u64>;
    /// Milliseconds since the Unix epoch.
    fn now_ms(&self) -> i64;
}
