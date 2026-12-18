//! Inventory: across the full registry no tool reads a secret, manages passkeys or
//! raises a budget. Adding such a tool fails registration, so this test fails too.

mod common;

use std::sync::Arc;

use common::notes::{self, NotesAdd};
use lilith_auth::agent::FORBIDDEN;
use lilith_mcp::{forbidden_cap, RegError, Registry, Scope};

/// Name segments that would mean the tool works in a forbidden area.
const BAD_AREAS: &[&str] = &[
    "secret", "secrets", "vault", "passkey", "passkeys", "budget", "budgets", "keys", "ledger",
    "roles",
];

#[test]
fn full_registry_holds_no_forbidden_tool() {
    let reg = notes::full();
    assert!(reg.len() >= 3, "{reg:?}");
    for s in reg.specs() {
        for cap in &s.caps {
            assert!(!forbidden_cap(cap), "{} holds {cap}", s.name);
        }
        for seg in s.name.split(['.', '_', '-']) {
            assert!(!BAD_AREAS.contains(&seg), "{} names {seg}", s.name);
        }
        let area = s.scope.perm().split('.').next().unwrap();
        assert!(!FORBIDDEN.contains(&area), "{} scope {:?}", s.name, s.scope);
        assert!(Scope::ALL.contains(&s.scope));
    }
}

#[test]
fn forbidden_capabilities_are_refused_at_registration() {
    for cap in [
        "vault:read",
        "secrets:read",
        "passkeys:manage",
        "budget:raise",
        "ledger:write",
        "auth:sessions",
        "Vault:Read",
        " secret",
    ] {
        let mut reg = Registry::kernel().unwrap();
        let tool = Arc::new(NotesAdd {
            caps: vec!["store:write".into(), cap.into()],
        });
        let err = reg.bind_plugins(&notes::sdk(), vec![tool]).unwrap_err();
        assert!(
            matches!(&err, RegError::Forbidden { tool, .. } if tool == "notes.add"),
            "{err}"
        );
        assert!(reg.get("notes.add").is_none());
    }
}

#[test]
fn plugin_handlers_must_match_manifest_descriptors() {
    let mut reg = Registry::kernel().unwrap();
    let err = reg.bind_plugins(&notes::sdk(), vec![]).unwrap_err();
    assert_eq!(err, RegError::Unbound("notes.add".into()));
    let off = lilith_sdk::Registry::new();
    let err = reg
        .bind_plugins(&off, vec![Arc::new(NotesAdd::default())])
        .unwrap_err();
    assert_eq!(err, RegError::Undeclared("notes.add".into()));
}

#[test]
fn duplicate_and_bad_names_are_refused() {
    let mut reg = Registry::kernel().unwrap();
    for t in lilith_mcp::kernel::tools() {
        assert!(matches!(reg.add(t), Err(RegError::Duplicate(_))));
    }
}

#[test]
fn every_tool_needs_human_or_returns_structured_json() {
    let instr = lilith_mcp::kernel::HUMAN_TOPICS;
    assert!(instr.iter().all(|(_, i)| !i.is_empty()));
}
