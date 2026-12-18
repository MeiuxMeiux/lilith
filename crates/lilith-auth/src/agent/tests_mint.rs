//! Minting: forbidden scopes, live admin, step-up, scope ceiling, list.

use super::tests_rig::{rig, NoAudit, DAY, MIN, T0};
use super::*;

const ROWS: &str = "SELECT COUNT(*) FROM agent_tokens";

#[test]
fn forbidden_scopes_have_no_variant_and_refuse_by_name() {
    for name in [
        "secrets",
        "secrets.read",
        "secrets.write",
        "passkeys.manage",
        "passkeys.add",
        "budgets.raise",
        "budgets.view",
        "roles.manage",
        "roles.grant",
    ] {
        let got = Scope::parse(name);
        assert!(
            matches!(got, Err(Error::ForbiddenScope(_))),
            "{name}: {got:?}"
        );
    }
    for s in Scope::ALL {
        let area = s.perm().split('.').next().unwrap();
        assert!(!FORBIDDEN.contains(&area), "{s:?} is in a forbidden area");
        assert_eq!(Scope::parse(s.perm()).unwrap(), s);
    }
    let got = Scope::parse("users.manage");
    assert!(matches!(got, Err(Error::UnknownScope(_))), "{got:?}");
    assert!(matches!(Scope::parse(""), Err(Error::UnknownScope(_))));
}

#[test]
fn minting_needs_a_fresh_step_up() {
    let r = rig();
    for ago in [None, Some(5 * MIN), Some(60 * MIN)] {
        let s = r.session(r.admin, ago);
        let got =
            r.ag.mint(&r.store, &r.audit, &s, "Bot", &[Scope::ContentView], DAY);
        assert!(matches!(got, Err(Error::StepUp)), "{ago:?}: {got:?}");
    }
    assert_eq!(r.count(ROWS), 0);
    assert!(r.events().is_empty());
}

#[test]
fn minting_needs_a_live_admin_holding_every_scope() {
    let r = rig();
    let ed = r.session(r.editor, Some(0));
    let got =
        r.ag.mint(&r.store, &r.audit, &ed, "Bot", &[Scope::ContentEdit], DAY);
    assert!(
        matches!(got, Err(Error::Forbidden(ref p)) if p == MINT),
        "{got:?}"
    );
    let clerk = r.session(r.usermgr, Some(0));
    let both = [Scope::ContentView, Scope::AuditView];
    let got = r.ag.mint(&r.store, &r.audit, &clerk, "Bot", &both, DAY);
    assert!(
        matches!(got, Err(Error::Forbidden(ref p)) if p == "audit.view"),
        "{got:?}"
    );
    assert_eq!(r.count(ROWS), 0, "a refused mint writes nothing");
    let ok = r.ag.mint(
        &r.store,
        &r.audit,
        &clerk,
        "Bot",
        &[Scope::ContentView],
        DAY,
    );
    assert!(ok.is_ok(), "{ok:?}");
    let gone = r.session(r.admin, Some(0));
    crate::rbac::in_tx(&r.store, |c| {
        crate::rbac::remove_user(c, &NoAudit, r.owner, r.admin)
    })
    .unwrap();
    let got =
        r.ag.mint(&r.store, &r.audit, &gone, "Bot", &[Scope::ContentView], DAY);
    assert!(
        matches!(got, Err(Error::Forbidden(_))),
        "removed admin: {got:?}"
    );
}

#[test]
fn bad_label_ttl_and_empty_scopes_are_refused() {
    let r = rig();
    let s = r.session(r.admin, Some(0));
    let one = [Scope::ContentView];
    let m = |l: &str, sc: &[Scope], ttl| r.ag.mint(&r.store, &r.audit, &s, l, sc, ttl);
    assert!(matches!(m(" ", &one, DAY), Err(Error::BadLabel)));
    assert!(matches!(
        m(&"x".repeat(65), &one, DAY),
        Err(Error::BadLabel)
    ));
    assert!(matches!(m("a\nb", &one, DAY), Err(Error::BadLabel)));
    assert!(matches!(m("Bot", &[], DAY), Err(Error::NoScopes)));
    assert!(matches!(m("Bot", &one, TTL_MS.0 - 1), Err(Error::BadTtl)));
    assert!(matches!(m("Bot", &one, TTL_MS.1 + 1), Err(Error::BadTtl)));
    assert_eq!(r.count(ROWS), 0);
}

#[test]
fn minted_token_shows_once_and_lists_without_secret() {
    let r = rig();
    let scopes = [Scope::ContentEdit, Scope::ContentView, Scope::ContentEdit];
    let m = r.mint(&scopes);
    assert!(m.token.starts_with(TAG) && m.token.contains(&m.prefix));
    assert!(
        !format!("{m:?}").contains(&m.token),
        "Debug hides the token"
    );
    let list = r.ag.list(&r.store, r.admin).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].scopes, vec![Scope::ContentView, Scope::ContentEdit]);
    assert_eq!(list[0].expires_ms, T0 + DAY);
    assert!(!format!("{list:?}").contains(&m.token));
    let got = r.ag.list(&r.store, r.editor);
    assert!(matches!(got, Err(Error::Forbidden(_))), "{got:?}");
    let ev = r.events();
    assert!(matches!(&ev[0], Event::Minted { actor, id, .. } if *actor == r.admin && *id == m.id));
}

#[test]
fn legacy_users_manage_still_mints_for_one_version() {
    let r = rig();
    let u = crate::rbac::in_tx(&r.store, |c| {
        crate::rbac::create_role(
            c,
            &NoAudit,
            r.owner,
            "legacy",
            &[MINT_LEGACY, "content.view"],
        )?;
        crate::rbac::create_user(c, &NoAudit, r.owner, "Nocturne Legacy", "legacy")
    })
    .unwrap();
    let s = r.session(u, Some(0));
    let ok =
        r.ag.mint(&r.store, &r.audit, &s, "Bot", &[Scope::ContentView], DAY);
    assert!(ok.is_ok(), "{ok:?}");
    assert!(r.ag.list(&r.store, u).is_ok());
}
