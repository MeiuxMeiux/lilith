//! The host port: who is calling (session + CSRF from the head) and live RBAC checks.
//! The plugin never reads sessions or tokens itself.

use axum::http::HeaderMap;

/// Upload items and edit what you can see.
pub const UPLOAD_PERM: &str = "media.upload";
/// Edit any item's metadata and consent.
pub const MANAGE_PERM: &str = "media.manage";

/// The signed-in caller, resolved by the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: String,
    pub csrf_ok: bool,
}

/// Host services for the staff routes.
pub trait Host: Send + Sync {
    /// The signed-in member, `None` without a live session.
    fn who(&self, head: &HeaderMap) -> Option<Caller>;
    /// Does `member` hold `perm` right now (RBAC read live, never a token)?
    fn can(&self, member: &str, perm: &str) -> bool;
}
