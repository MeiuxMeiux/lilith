//! The host authorization port for the public vote route (W4-04): the host resolves
//! the caller from the request head and answers permission checks live from RBAC.

use axum::http::HeaderMap;

/// Permission a voter must hold (registered by the plugin manifest).
pub const VOTE_PERM: &str = "community.vote";

/// Who is calling, resolved by the host from the request head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voter {
    pub id: String,
    pub csrf_ok: bool,
}

/// Host authorization: session + CSRF from the head, RBAC read live (never a token).
pub trait Gate: Send + Sync {
    /// The signed-in member, `None` without a live session.
    fn who(&self, head: &HeaderMap) -> Option<Voter>;
    /// Does `member` hold `perm` right now?
    fn can(&self, member: &str, perm: &str) -> bool;
}
