//! Owner recovery link: refused before setup, single use, 30 minutes, hash at rest,
//! supersedes, adds a passkey to the existing owner (never a user), fully audited.

use super::tests_rig::{rig, MIN};
use super::*;

const LINKS: &str = "SELECT COUNT(*) FROM setup_links WHERE used_ms IS NULL";

fn bogus() -> crate::webauthn::RegisterPublicKeyCredential {
    serde_json::from_value(
        serde_json::json!({"id": "", "rawId": "", "type": "public-key",
        "response": {"attestationObject": "", "clientDataJSON": ""}, "extensions": {}}),
    )
    .unwrap()
}

#[test]
fn setup_link_refused_once_an_owner_exists_and_recovery_only_after() {
    let r = rig();
    let got = r.set.mint_recovery(&r.store, &r.audit);
    assert!(matches!(got, Err(Error::NoOwner)), "no owner yet: {got:?}");
    let (owner, ..) = r.staffed();
    let got = r.set.mint_setup(&r.store, &r.audit);
    assert!(matches!(got, Err(Error::OwnerExists)), "{got:?}");
    let m = r.set.mint_recovery(&r.store, &r.audit).unwrap();
    assert!(
        !format!("{m:?}").contains(&m.token),
        "Debug hides the token"
    );
    assert_eq!(m.expires_ms - r.clock.now_ms(), SETUP_TTL_MS);
    let stored: (Vec<u8>, Ulid) = r
        .store
        .read(|c| {
            c.one(
                "SELECT token_hash, user_id FROM setup_links WHERE id = ?1",
                [m.id],
            )
        })
        .unwrap();
    assert_eq!(stored.0.len(), 32, "a SHA-256 at rest");
    assert_ne!(stored.0, m.token.as_bytes(), "never the token");
    assert_eq!(stored.1, owner, "bound to the owner at mint");
    let minted = Event::Minted {
        kind: Kind::Recovery,
        actor: None,
        id: m.id,
        role: "owner".into(),
        expires_ms: m.expires_ms,
    };
    assert_eq!(r.events().last(), Some(&minted), "audited as recovery");
}

#[test]
fn recovery_adds_a_passkey_to_the_owner_once_and_never_a_user() {
    let r = rig();
    let (owner, ..) = r.staffed();
    let users = r.count("SELECT COUNT(*) FROM users");
    let old = r.set.mint_recovery(&r.store, &r.audit).unwrap();
    let m = r.set.mint_recovery(&r.store, &r.audit).unwrap();
    assert_eq!(r.count(LINKS), 1, "a new link supersedes the old");
    let got = r.set.redeem_setup(&r.store, &r.audit, &old.token, "Owner");
    assert!(matches!(got, Err(Error::Used)), "{got:?}");
    let (ch, ccr) = r
        .set
        .redeem_setup(&r.store, &r.audit, &m.token, "Ignored Name")
        .unwrap();
    assert_eq!(
        ccr.public_key.user.name, "Nocturne Owner",
        "the existing owner"
    );
    let again = r.set.redeem_setup(&r.store, &r.audit, &m.token, "Owner");
    assert!(matches!(again, Err(Error::Used)), "single use: {again:?}");
    // The owner already holds a passkey: a recovery finish goes on to the ceremony
    // (here a bogus credential) instead of refusing OwnerExists like a setup link.
    let got = r.set.finish_setup(&r.store, &r.audit, ch, &bogus(), "Key");
    assert!(matches!(got, Err(Error::Passkey(_))), "{got:?}");
    let (user, _) = r.complete(Kind::Setup, ch);
    assert_eq!(user, owner);
    assert_eq!(r.count("SELECT COUNT(*) FROM users"), users, "no new user");
    let n = "SELECT COUNT(*) FROM passkeys WHERE revoked_at IS NULL";
    assert_eq!(r.count(n), 2, "old passkey kept; the owner reviews devices");
    let redeemed = Event::Redeemed {
        kind: Kind::Recovery,
        id: m.id,
        user: Some(owner),
        refused: None,
    };
    assert!(r.events().contains(&redeemed));
    assert!(!format!("{:?}", r.events()).contains(&m.token));
}

#[test]
fn recovery_link_dies_after_thirty_minutes_and_stays_burned() {
    let r = rig();
    r.staffed();
    let m = r.set.mint_recovery(&r.store, &r.audit).unwrap();
    r.clock.advance(30 * MIN);
    let got = r.set.redeem_setup(&r.store, &r.audit, &m.token, "Owner");
    assert!(matches!(got, Err(Error::Expired)), "{got:?}");
    let got = r.set.redeem_setup(&r.store, &r.audit, &m.token, "Owner");
    assert!(matches!(got, Err(Error::Used)), "{got:?}");
    let refused = Event::Redeemed {
        kind: Kind::Recovery,
        id: m.id,
        user: None,
        refused: Some(Error::Expired.to_string()),
    };
    assert_eq!(r.events().last(), Some(&refused));
}

#[test]
fn recovery_rows_never_turn_a_passkeyless_owner_back_into_setup() {
    let r = rig();
    rbac::in_tx(&r.store, |c| {
        rbac::create_first_owner(c, &RbacBridge(&r.audit), "Nocturne Owner")
    })
    .unwrap();
    r.set.mint_recovery(&r.store, &r.audit).unwrap();
    assert!(!r.set.needs_setup(&r.store).unwrap(), "still no setup link");
    r.set.mint_recovery(&r.store, &r.audit).unwrap();
    let got = r.set.mint_setup(&r.store, &r.audit);
    assert!(matches!(got, Err(Error::OwnerExists)), "{got:?}");
}
