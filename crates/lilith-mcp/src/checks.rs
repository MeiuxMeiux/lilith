//! Registration checks shared by the registry and the kernel binder: forbidden
//! capabilities, write-class scopes for mutating tools (SEC-ML M3) and tool caps
//! against a plugin's manifest grants (M4).

use lilith_auth::agent::Scope;

/// Capability prefixes no tool may hold: reading secrets, managing passkeys or raising
/// budgets (and the vault, ledger and auth areas behind them). Matches the sdk's
/// refused plugin capabilities, plus the plain words.
pub const FORBIDDEN_CAPS: &[&str] = &[
    "vault", "secret", "passkey", "auth", "budget", "ledger", "keys", "webauthn",
];

/// True when `cap` falls in a forbidden area (case-insensitive prefix).
pub fn forbidden_cap(cap: &str) -> bool {
    let cap = cap.trim().to_ascii_lowercase();
    FORBIDDEN_CAPS.iter().any(|p| cap.starts_with(p))
}

/// True for the edit/publish-class scopes a mutating tool may sit on. View scopes
/// (`*.view`) never carry a write: a read-only token must not reach one by tool choice.
pub const fn write_class(scope: Scope) -> bool {
    match scope {
        Scope::ContentEdit
        | Scope::ContentPublish
        | Scope::CommentsModerate
        | Scope::SupportReply
        | Scope::DantalionIngest => true,
        Scope::ContentView | Scope::SupportView | Scope::UsersView | Scope::AuditView => false,
    }
}

/// True when the manifest `grants` cover the tool capability `cap`: an exact grant, or
/// `store:read` / `store:write` under `store:own` (the plugin's own tables).
pub fn cap_granted(cap: &str, grants: &[String]) -> bool {
    let cap = cap.trim();
    let own = matches!(cap, "store:read" | "store:write");
    grants.iter().any(|g| g == cap || (own && g == "store:own"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_scopes_are_not_write_class() {
        let writes: Vec<Scope> = Scope::ALL.into_iter().filter(|s| write_class(*s)).collect();
        assert_eq!(writes.len(), 5);
        assert!(!write_class(Scope::ContentView));
        assert!(write_class(Scope::ContentPublish));
    }

    #[test]
    fn store_own_covers_read_and_write_only() {
        let g = vec!["store:own".to_string(), "mail:send".to_string()];
        assert!(cap_granted("store:read", &g) && cap_granted("store:write", &g));
        assert!(cap_granted("mail:send", &g));
        assert!(!cap_granted("mail:read", &g) && !cap_granted("storage:mail", &g));
        assert!(!cap_granted("store:write", &["mail:send".to_string()]));
    }
}
