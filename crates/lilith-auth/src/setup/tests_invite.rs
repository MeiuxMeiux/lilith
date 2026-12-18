//! Invites: single use, expiry, role applied, live-checked minter, owner only by owners.

use super::tests_rig::{rig, MIN};
use super::*;

fn role(r: &super::tests_rig::Rig, user: Ulid) -> String {
    r.store
        .read(|c| Ok(rbac::role_of(c, user)))
        .unwrap()
        .unwrap()
}

#[test]
fn invite_is_single_use_and_applies_its_role() {
    let r = rig();
    let (_, admin, _) = r.staffed();
    let m = r
        .set
        .mint_invite(&r.store, &r.audit, admin, true, "editor", 60 * MIN)
        .unwrap();
    let (ch, _) = r
        .set
        .redeem_invite(&r.store, &r.audit, &m.token, "Nocturne Writer")
        .unwrap();
    let got = r.set.redeem_invite(&r.store, &r.audit, &m.token, "Again");
    assert!(matches!(got, Err(Error::Used)), "{got:?}");
    let (user, _) = r.complete(Kind::Invite, ch);
    assert_eq!(role(&r, user), "editor");
    let created = rbac::Event::UserCreated {
        actor: Some(admin),
        user,
        role: "editor".into(),
    };
    let ev = r.events();
    assert!(ev.contains(&Event::Rbac(created)));
    assert!(ev.iter().any(|e| matches!(e,
        Event::Minted { kind: Kind::Invite, actor: Some(a), .. } if *a == admin)));
    assert!(!format!("{ev:?}").contains(&m.token));
}

#[test]
fn invite_expires_and_stays_burned() {
    let r = rig();
    let (_, admin, _) = r.staffed();
    let m = r
        .set
        .mint_invite(&r.store, &r.audit, admin, true, "support", 10 * MIN)
        .unwrap();
    r.clock.advance(10 * MIN);
    let got = r.set.redeem_invite(&r.store, &r.audit, &m.token, "Late");
    assert!(matches!(got, Err(Error::Expired)), "{got:?}");
    let got = r.set.redeem_invite(&r.store, &r.audit, &m.token, "Late");
    assert!(matches!(got, Err(Error::Used)), "{got:?}");
    assert_eq!(
        r.count("SELECT COUNT(*) FROM users WHERE role = 'support'"),
        0
    );
}

#[test]
fn only_live_inviters_mint_and_never_owner() {
    let r = rig();
    let (owner, admin, editor) = r.staffed();
    let got = r
        .set
        .mint_invite(&r.store, &r.audit, editor, true, "member", MIN);
    assert!(
        matches!(got, Err(Error::Rbac(rbac::Error::Forbidden(_)))),
        "{got:?}"
    );
    // Owners may mint co-owner invites (tests/owner_invite.rs); nobody else may.
    let got = r
        .set
        .mint_invite(&r.store, &r.audit, admin, true, "owner", MIN);
    assert!(matches!(got, Err(Error::OwnerInvite)), "{got:?}");
    let got = r
        .set
        .mint_invite(&r.store, &r.audit, admin, true, "member", MIN - 1);
    assert!(matches!(got, Err(Error::BadTtl)), "{got:?}");
    let got = r
        .set
        .mint_invite(&r.store, &r.audit, admin, true, "ghost", MIN);
    assert!(
        matches!(got, Err(Error::Rbac(rbac::Error::UnknownRole(_)))),
        "{got:?}"
    );
    let sql = "SELECT COUNT(*) FROM invites";
    assert_eq!(r.count(sql), 0, "refusals write nothing");
    let raw = r.store.write(|c| {
        c.execute(
            "INSERT INTO invites (id, token_hash, role, created_by, created_ms, expires_ms)
             VALUES ('x', x'00', 'owner', ?1, 0, 1)",
            [owner],
        )
    });
    assert!(raw.is_err(), "the schema refuses owner invites too");
}

#[test]
fn invite_cannot_reach_beyond_the_minters_permissions() {
    let r = rig();
    let (owner, admin, _) = r.staffed();
    rbac::in_tx(&r.store, |c| {
        let b = RbacBridge(&r.audit);
        rbac::create_role(c, &b, owner, "treasurer", &["settings.passphrase"])
    })
    .unwrap();
    let got = r
        .set
        .mint_invite(&r.store, &r.audit, admin, true, "treasurer", MIN);
    assert!(
        matches!(got, Err(Error::Rbac(rbac::Error::Forbidden(_)))),
        "{got:?}"
    );
    r.set
        .mint_invite(&r.store, &r.audit, owner, true, "treasurer", MIN)
        .unwrap();
}

#[test]
fn demoted_minter_kills_outstanding_invites() {
    let r = rig();
    let (owner, admin, _) = r.staffed();
    let m = r
        .set
        .mint_invite(&r.store, &r.audit, admin, true, "editor", 60 * MIN)
        .unwrap();
    rbac::in_tx(&r.store, |c| {
        rbac::set_role(c, &RbacBridge(&r.audit), owner, admin, "member")
    })
    .unwrap();
    let got = r.set.redeem_invite(&r.store, &r.audit, &m.token, "Writer");
    assert!(
        matches!(got, Err(Error::Rbac(rbac::Error::Forbidden(_)))),
        "{got:?}"
    );
    let got = r.set.redeem_invite(&r.store, &r.audit, &m.token, "Writer");
    assert!(matches!(got, Err(Error::Used)), "{got:?}");
}
