//! The closed scope set. A scope names the one RBAC permission it exercises; forbidden
//! areas (secrets, passkeys, budgets, roles) have no variant, so they cannot be minted.

use super::{Error, Result};

/// What an agent token may do. Closed: adding a variant is a code change and review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    ContentView,
    ContentEdit,
    ContentPublish,
    CommentsModerate,
    SupportView,
    SupportReply,
    UsersView,
    AuditView,
    /// W7-03: stage archive items through Dantalion's agent feed (staging only; a
    /// person or a rule promotes). REVIEW: added to the closed list 2026-11-23.
    DantalionIngest,
}

/// Scope name prefixes that can never be granted to a token (typed refusal on parse).
pub const FORBIDDEN: &[&str] = &["secrets", "passkeys", "budgets", "roles"];

impl Scope {
    /// Every scope, in declaration order.
    pub const ALL: [Scope; 9] = [
        Scope::ContentView,
        Scope::ContentEdit,
        Scope::ContentPublish,
        Scope::CommentsModerate,
        Scope::SupportView,
        Scope::SupportReply,
        Scope::UsersView,
        Scope::AuditView,
        Scope::DantalionIngest,
    ];

    /// The RBAC permission this scope exercises (and the minter must hold, live).
    pub const fn perm(self) -> &'static str {
        match self {
            Scope::ContentView => "content.view",
            Scope::ContentEdit => "content.edit",
            Scope::ContentPublish => "content.publish",
            Scope::CommentsModerate => "comments.moderate",
            Scope::SupportView => "support.view",
            Scope::SupportReply => "support.reply",
            Scope::UsersView => "users.view",
            Scope::AuditView => "audit.view",
            Scope::DantalionIngest => "dantalion.ingest",
        }
    }

    /// Parse a scope name (the permission string). Forbidden areas get
    /// [`Error::ForbiddenScope`]; anything else unknown gets [`Error::UnknownScope`].
    pub fn parse(name: &str) -> Result<Scope> {
        let area = name.split('.').next().unwrap_or("");
        if FORBIDDEN.contains(&area) {
            return Err(Error::ForbiddenScope(name.into()));
        }
        Scope::ALL
            .into_iter()
            .find(|s| s.perm() == name)
            .ok_or_else(|| Error::UnknownScope(name.into()))
    }
}

/// Stored form: sorted, deduplicated, space-separated permission names.
pub(super) fn encode(scopes: &[Scope]) -> String {
    let mut v = scopes.to_vec();
    v.sort();
    v.dedup();
    v.iter().map(|s| s.perm()).collect::<Vec<_>>().join(" ")
}

/// Inverse of [`encode`]; an unknown stored name grants nothing (fails closed).
pub(super) fn decode(stored: &str) -> Vec<Scope> {
    stored
        .split(' ')
        .filter_map(|n| Scope::parse(n).ok())
        .collect()
}
