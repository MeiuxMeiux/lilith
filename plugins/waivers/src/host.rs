//! The host port: sessions, live RBAC, step-up, guardianship and the client address.

use axum::http::{Extensions, HeaderMap};

/// One person a member may sign for: an opaque id and a display name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependent {
    pub id: String,
    pub name: String,
}

/// Host services, read live per request.
pub trait Host: Send + Sync {
    /// The signed-in member id.
    fn who(&self, head: &HeaderMap) -> Option<String>;
    /// Does `member` hold `perm` right now?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// Has this session passed a fresh passkey step-up (needed to publish)?
    fn stepped_up(&self, head: &HeaderMap) -> bool;
    /// May `member` sign or attest for `dependent` (a guardian of it)?
    fn may_sign(&self, member: &str, dependent: &str) -> bool;
    /// The people `member` may sign for, in display order.
    fn dependents(&self, member: &str) -> Vec<Dependent>;
    /// The client address as the host sees it (only its salted hash is stored). The
    /// extensions carry the host's connection info (e.g. axum `ConnectInfo`).
    fn ip(&self, head: &HeaderMap, ext: &Extensions) -> String;
}
