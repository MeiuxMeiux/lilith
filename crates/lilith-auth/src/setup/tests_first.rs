//! First-boot setup link: single use, 30 minutes, never a second owner.

use super::tests_rig::{rig, MIN};
use super::*;

const OWNERS: &str = "SELECT COUNT(*) FROM users WHERE role = 'owner'";

#[test]
fn link_registers_the_first_owner_once() {
    let r = rig();
    assert!(r.set.needs_setup(&r.store).unwrap());
    let m = r.set.mint_setup(&r.store, &r.audit).unwrap();
    assert!(
        !format!("{m:?}").contains(&m.token),
        "Debug hides the token"
    );
    let (ch, ccr) = r
        .set
        .redeem_setup(&r.store, &r.audit, &m.token, " Nocturne Owner ")
        .unwrap();
    assert_eq!(ccr.public_key.user.name, "Nocturne Owner");
    let again = r.set.redeem_setup(&r.store, &r.audit, &m.token, "Second");
    assert!(matches!(again, Err(Error::Used)), "{again:?}");
    let (owner, _) = r.complete(Kind::Setup, ch);
    assert_eq!(r.count(OWNERS), 1);
    assert!(!r.set.needs_setup(&r.store).unwrap());
    let ev = r.events();
    assert!(matches!(
        ev[0],
        Event::Minted {
            kind: Kind::Setup,
            actor: None,
            ..
        }
    ));
    let created = rbac::Event::UserCreated {
        actor: None,
        user: owner,
        role: "owner".into(),
    };
    assert_eq!(ev[1], Event::Rbac(created));
    let redeemed = Event::Redeemed {
        kind: Kind::Setup,
        id: m.id,
        user: Some(owner),
        refused: None,
    };
    assert_eq!(ev[2], redeemed);
    assert!(
        !format!("{ev:?}").contains(&m.token),
        "audit never holds the token"
    );
}

#[test]
fn link_dies_after_thirty_minutes_and_stays_burned() {
    let r = rig();
    let m = r.set.mint_setup(&r.store, &r.audit).unwrap();
    assert_eq!(m.expires_ms - r.clock.now_ms(), SETUP_TTL_MS);
    r.clock.advance(30 * MIN);
    let got = r.set.redeem_setup(&r.store, &r.audit, &m.token, "Owner");
    assert!(matches!(got, Err(Error::Expired)), "{got:?}");
    let got = r.set.redeem_setup(&r.store, &r.audit, &m.token, "Owner");
    assert!(matches!(got, Err(Error::Used)), "{got:?}");
    assert_eq!(r.count("SELECT COUNT(*) FROM users"), 0);
    let burned = r.events().into_iter().any(|e| {
        matches!(e, Event::Redeemed { refused: Some(ref why), user: None, .. } if why.contains("expired"))
    });
    assert!(burned, "the expired use is audited");
}

#[test]
fn owner_exists_refuses_mint_and_redeem() {
    let r = rig();
    let early = r.set.mint_setup(&r.store, &r.audit).unwrap();
    let late = r.set.mint_setup(&r.store, &r.audit).unwrap();
    let got = r
        .set
        .redeem_setup(&r.store, &r.audit, &early.token, "Owner");
    assert!(
        matches!(got, Err(Error::Used)),
        "minting supersedes: {got:?}"
    );
    let (ch, _) = r
        .set
        .redeem_setup(&r.store, &r.audit, &late.token, "Owner")
        .unwrap();
    r.complete(Kind::Setup, ch);
    let got = r.set.mint_setup(&r.store, &r.audit);
    assert!(matches!(got, Err(Error::OwnerExists)), "{got:?}");
    let got = r.set.redeem_setup(&r.store, &r.audit, "deadbeef", "Owner");
    assert!(matches!(got, Err(Error::Unknown)), "{got:?}");
    assert_eq!(r.count(OWNERS), 1);
}

#[test]
fn unfinished_setup_resumes_the_same_owner_never_a_second() {
    let r = rig();
    let a = r.set.mint_setup(&r.store, &r.audit).unwrap();
    r.set
        .redeem_setup(&r.store, &r.audit, &a.token, "Owner")
        .unwrap();
    // The ceremony never finished: the owner has no passkey, so setup is still needed.
    assert!(r.set.needs_setup(&r.store).unwrap());
    let b = r.set.mint_setup(&r.store, &r.audit).unwrap();
    let (ch, _) = r
        .set
        .redeem_setup(&r.store, &r.audit, &b.token, "Intruder")
        .unwrap();
    assert_eq!(r.count(OWNERS), 1);
    assert_eq!(r.count("SELECT COUNT(*) FROM users"), 1);
    let (user, _) = r.complete(Kind::Setup, ch);
    let first: (Ulid,) = r
        .store
        .read(|c| c.one("SELECT user_id FROM setup_links WHERE id = ?1", [a.id]))
        .unwrap();
    assert_eq!(first.0, user);
}

#[test]
fn install_with_users_not_made_by_setup_is_refused() {
    let r = rig();
    rbac::in_tx(&r.store, |c| {
        rbac::create_first_owner(c, &RbacBridge(&r.audit), "Nocturne Owner")
    })
    .unwrap();
    let got = r.set.mint_setup(&r.store, &r.audit);
    assert!(matches!(got, Err(Error::OwnerExists)), "{got:?}");
    assert!(!r.set.needs_setup(&r.store).unwrap());
}
