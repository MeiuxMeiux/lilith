//! RBAC audit events and the hook that appends them on the change's own connection.

use lilith_store::{Conn, Ulid};

/// A grant's subtree scope: (`kind`, root `ref`); `None` = global.
pub type ScopeRef = Option<(String, String)>;

/// One role or permission change, as handed to the audit appender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    UserCreated {
        actor: Option<Ulid>,
        user: Ulid,
        role: String,
    },
    RoleChanged {
        actor: Ulid,
        user: Ulid,
        from: String,
        to: String,
    },
    UserRemoved {
        actor: Ulid,
        user: Ulid,
        role: String,
    },
    RoleCreated {
        actor: Ulid,
        role: String,
        perms: Vec<String>,
    },
    PermGranted {
        actor: Ulid,
        role: String,
        perm: String,
    },
    PermRevoked {
        actor: Ulid,
        role: String,
        perm: String,
    },
    /// W3-04a: an extra role grant (`user_roles`) was added.
    GrantAssigned {
        actor: Ulid,
        grant: Ulid,
        user: Ulid,
        role: String,
        scope: ScopeRef,
        expires_ms: Option<i64>,
    },
    /// W3-04a: a grant's scope changed (needs `roles.scope`).
    GrantScoped {
        actor: Ulid,
        grant: Ulid,
        scope: ScopeRef,
    },
    GrantRevoked {
        actor: Ulid,
        grant: Ulid,
    },
    /// W3-04a: a subtree root was registered in `rbac_scopes`.
    ScopeDefined {
        actor: Ulid,
        kind: String,
        id: String,
    },
}

/// Receives every RBAC change. The kernel's hash-chained appender (K1-07) implements
/// this later; it writes on `c`, inside the same transaction as the change.
pub trait AuditHook {
    fn record(&self, c: &Conn<'_>, event: &Event) -> lilith_store::Result<()>;
}
