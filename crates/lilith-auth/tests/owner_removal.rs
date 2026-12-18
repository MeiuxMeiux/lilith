//! Owner removal: step-up, 24 h visible delay the target can cancel, live owner at
//! apply, never the last owner; a demoted minter's owner invite seats nobody.

mod owner_kit;

use lilith_auth::rbac::{self, Error as R};
use lilith_auth::setup::{Error as E, OWNER_REMOVAL_DELAY_MS};
use owner_kit::{rig, T0};

#[test]
fn owner_removal_waits_a_day_target_cancels_last_owner_stays() {
    let r = rig();
    let b = r.second_owner();
    let go = |a, up| {
        r.set
            .start_owner_removal(&r.store, &r.a, (a, up), b, "admin")
    };
    assert!(matches!(go(r.owner, false), Err(E::StepUp)));
    let me = r
        .set
        .start_owner_removal(&r.store, &r.a, (r.owner, true), r.owner, "admin");
    assert!(matches!(me, Err(E::Rbac(R::Invalid(_)))), "{me:?}");
    let p = go(r.owner, true).unwrap();
    assert_eq!(p.due_ms, T0 + OWNER_REMOVAL_DELAY_MS);
    assert!(matches!(go(r.owner, true), Err(E::RemovalPending)));
    assert_eq!(
        r.set.owner_removal(&r.store, b).unwrap(),
        Some(p),
        "the target sees it"
    );
    let apply = |a| r.set.apply_owner_removal(&r.store, &r.a, (a, true), b);
    assert!(matches!(apply(r.owner), Err(E::RemovalNotDue)));
    r.set.cancel_owner_removal(&r.store, &r.a, b, b).unwrap();
    assert_eq!(r.role(b), "owner");
    go(r.owner, true).unwrap();
    r.clock.advance(OWNER_REMOVAL_DELAY_MS);
    let up = r
        .set
        .apply_owner_removal(&r.store, &r.a, (r.owner, false), b);
    assert!(matches!(up, Err(E::StepUp)));
    apply(r.owner).unwrap();
    assert_eq!(r.role(b), "admin");
    let want = [
        "removal_started",
        "removal_cancelled",
        "removal_started",
        "removal_done",
    ];
    assert_eq!(r.steps(), want);
    let last = rbac::in_tx(&r.store, |c| {
        rbac::set_role(c, &r.a, r.owner, r.owner, "admin")
    });
    assert!(matches!(last, Err(R::LastOwner)), "{last:?}");
}

#[test]
fn a_demoted_minter_cannot_seat_an_owner() {
    let r = rig();
    let b = r.second_owner();
    r.set
        .start_owner_removal(&r.store, &r.a, (b, true), r.owner, "admin")
        .unwrap();
    r.clock.advance(OWNER_REMOVAL_DELAY_MS - 60_000);
    let m = r.mint(r.owner, true).unwrap();
    r.clock.advance(60_000);
    r.set
        .apply_owner_removal(&r.store, &r.a, (b, true), r.owner)
        .unwrap();
    let got = r.set.redeem_invite(&r.store, &r.a, &m.token, "Nocturne Co");
    assert!(matches!(got, Err(E::OwnerInvite)), "{got:?}");
    let go = r
        .set
        .start_owner_removal(&r.store, &r.a, (r.owner, true), b, "admin");
    assert!(matches!(go, Err(E::Rbac(R::OwnerOnly))), "{go:?}");
}
