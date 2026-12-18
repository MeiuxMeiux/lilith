//! Entitlements (history kept, newest row wins) and lapses: a lapsed holder is refused
//! new reserves only; every existing row stays readable and exportable, unchanged.

mod common;

use common::{ada, bo, quiet, rig, NOW};
use lilith_plugin_credits::{CreditError, Source, Spend};

const FEATURE: &str = "nocturne.studio";

fn gated(h: &lilith_plugin_credits::Holder, units: u64) -> Spend<'_> {
    Spend {
        holder: h,
        feature: FEATURE,
        units,
        needs_entitlement: true,
    }
}

#[test]
fn entitlements_grant_revoke_and_expire_with_history() {
    let r = rig(quiet());
    let c = &r.credits;
    assert!(!c.entitled(&ada(), FEATURE).unwrap());
    c.entitle(
        &ada(),
        FEATURE,
        Source::Purchase,
        Some(NOW + 1_000),
        "nocturne-order-9",
    )
    .unwrap();
    assert!(c.entitled(&ada(), FEATURE).unwrap());
    assert!(!c.entitled(&bo(), FEATURE).unwrap());
    c.revoke(&ada(), FEATURE, Source::Admin, "nocturne-admin")
        .unwrap();
    assert!(!c.entitled(&ada(), FEATURE).unwrap());
    c.entitle(
        &ada(),
        FEATURE,
        Source::Admin,
        Some(NOW + 1_000),
        "nocturne-admin",
    )
    .unwrap();
    assert!(c.entitled(&ada(), FEATURE).unwrap());
    r.clock.advance(1_000);
    assert!(!c.entitled(&ada(), FEATURE).unwrap());
    let rows = c.export(&ada()).unwrap().entitlements;
    let actions: Vec<&str> = rows.iter().map(|e| e.1.as_str()).collect();
    assert_eq!(actions, ["grant", "revoke", "grant"]);
}

#[test]
fn a_lapse_refuses_new_reserves_but_never_touches_existing_rows() {
    let r = rig(quiet());
    let c = &r.credits;
    c.purchase(&ada(), "nocturne-order-1", 6, None).unwrap();
    c.entitle(
        &ada(),
        FEATURE,
        Source::Purchase,
        Some(NOW + 5_000),
        "nocturne-order-1",
    )
    .unwrap();
    let settled = c.reserve(&gated(&ada(), 4)).unwrap();
    c.settle(settled.id).unwrap();
    let live = c.reserve(&gated(&ada(), 2)).unwrap();
    // No balance left: refused.
    assert!(matches!(
        c.reserve(&gated(&ada(), 1)),
        Err(CreditError::Insufficient { .. })
    ));
    let before = c.export(&ada()).unwrap();
    // Entitlement lapses (still inside the hold TTL): refused for the gated feature.
    r.clock.advance(5_000);
    c.admin_grant(&ada(), "nocturne-admin", 3, None).unwrap();
    let e = c.reserve(&gated(&ada(), 1)).unwrap_err();
    assert!(matches!(e, CreditError::NotEntitled(f) if f == FEATURE));
    // The live hold is untouched by the lapse and still settles.
    c.settle(live.id).unwrap();
    let after = c.export(&ada()).unwrap();
    assert_eq!(after.entitlements, before.entitlements);
    assert_eq!(after.holds.len(), before.holds.len());
    assert!(after.holds.iter().all(|h| h.2 == "settled"));
    assert_eq!(&after.grants[..1], &before.grants[..]);
    // Ungated spending still works with the new admin grant.
    let _h = c.reserve(&common::spend(&ada(), 1)).unwrap();
}
