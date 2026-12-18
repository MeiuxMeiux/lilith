//! Co-owner invites: owner only, fresh step-up, one use, 24 h, 3 a day, member until
//! the passkey ceremony (which lilithd's tests/people_owner.rs runs end to end).

mod owner_kit;

use lilith_auth::setup::{Error as E, OWNER_INVITE_TTL_MS as DAY};
use owner_kit::{rig, T0};

#[test]
fn only_a_stepped_up_owner_mints_owner_invites() {
    let r = rig();
    assert!(matches!(r.mint(r.admin, false), Err(E::StepUp)));
    assert!(matches!(r.mint(r.admin, true), Err(E::OwnerInvite)));
    assert!(matches!(r.mint(r.owner, false), Err(E::StepUp)));
    assert_eq!(
        r.count("SELECT COUNT(*) FROM invites"),
        0,
        "refusals write nothing"
    );
    let m = r.mint(r.owner, true).unwrap();
    assert_eq!(m.expires_ms, T0 + DAY, "24 h, whatever ttl was asked");
    let ev = format!("{:?}", r.a.0.lock().unwrap());
    assert!(ev.contains("role: \"owner\"") && !ev.contains(&m.token));
}

#[test]
fn owner_invite_is_one_use_member_until_ceremony_and_expires() {
    let r = rig();
    let m = r.mint(r.owner, true).unwrap();
    r.set
        .redeem_invite(&r.store, &r.a, &m.token, "Nocturne Co")
        .unwrap();
    let again = r.set.redeem_invite(&r.store, &r.a, &m.token, "Again");
    assert!(matches!(again, Err(E::Used)), "{again:?}");
    let sql = "SELECT COUNT(*) FROM users WHERE role = 'owner'";
    assert_eq!(r.count(sql), 1, "no owner before a passkey exists");
    let late = r.mint(r.owner, true).unwrap();
    r.clock.advance(DAY);
    let got = r.set.redeem_invite(&r.store, &r.a, &late.token, "Late");
    assert!(matches!(got, Err(E::Expired)), "{got:?}");
}

#[test]
fn three_owner_invites_a_day_and_revoke() {
    let r = rig();
    let first = r.mint(r.owner, true).unwrap();
    r.mint(r.owner, true).unwrap();
    r.mint(r.owner, true).unwrap();
    assert!(matches!(r.mint(r.owner, true), Err(E::OwnerInviteCap)));
    r.clock.advance(DAY);
    r.mint(r.owner, true).unwrap();
    let rv = |a, up| r.set.revoke_owner_invite(&r.store, &r.a, a, up, first.id);
    assert!(matches!(rv(r.owner, false), Err(E::StepUp)));
    assert!(matches!(rv(r.admin, true), Err(E::OwnerInvite)));
    rv(r.owner, true).unwrap();
    let got = r.set.redeem_invite(&r.store, &r.a, &first.token, "Thief");
    assert!(matches!(got, Err(E::Used)), "{got:?}");
    assert_eq!(r.steps(), ["invite_revoked"]);
}
