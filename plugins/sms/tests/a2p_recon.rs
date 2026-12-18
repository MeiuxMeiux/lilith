//! SMS-A2P-RECON: a stuck A2P claim is listed after the threshold; release lets exactly
//! one new run through, confirm records the stated outcome and keeps the step refused;
//! resolutions are insert-only and audited. Routes: tests/a2p_recon_web.rs.
use crate::common;

use std::sync::atomic::Ordering;
use std::sync::Arc;

use common::a2p::{a2p, brand};
use common::{rig, Rig, ACCOUNT};
use lilith_plugin_sms::{A2pError, A2pEvent, A2pStep, FakeA2p, STUCK_AFTER_MS};

fn fake(fail: bool) -> Arc<FakeA2p> {
    let f = FakeA2p::new(ACCOUNT);
    Arc::new(if fail { f.failing() } else { f })
}

/// An approved brand plan whose run failed at the provider: claimed, never executed.
fn stuck_brand(r: &Rig) -> String {
    let (w, _) = a2p(r, Some(fake(true)));
    let h = w
        .plan(A2pStep::Brand, &brand(), None, "owner")
        .unwrap()
        .hash;
    w.approve(&h, "owner").unwrap();
    assert!(matches!(
        w.execute(&h, None, "owner"),
        Err(A2pError::Provider(_))
    ));
    h
}

fn age(r: &Rig) {
    r.clock.fetch_add(STUCK_AFTER_MS, Ordering::SeqCst);
}

#[test]
fn release_lets_exactly_one_new_run_through() {
    let r = rig();
    let h = stuck_brand(&r);
    let (w, seen) = a2p(&r, Some(fake(true)));
    assert!(
        w.stuck().unwrap().is_empty(),
        "young claim may be in flight"
    );
    let e = w.release(A2pStep::Brand, 0, "owner").unwrap_err();
    assert!(matches!(e, A2pError::NotStuck), "{e:?}");
    age(&r);
    let s = w.stuck().unwrap();
    assert_eq!((s.len(), s[0].step, s[0].gen), (1, A2pStep::Brand, 0));
    assert_eq!(s[0].plan_hash, h);
    w.release(A2pStep::Brand, 0, "owner").unwrap();
    let again = w.release(A2pStep::Brand, 0, "owner").unwrap_err();
    assert!(matches!(again, A2pError::NotStuck), "{again:?}");
    assert!(seen
        .lock()
        .unwrap()
        .iter()
        .any(|a| a.starts_with("sms.a2p_released")));
    // One run claims generation 1 (fails again); the next is refused before the provider.
    let f = fake(true);
    let (w, _) = a2p(&r, Some(f.clone()));
    assert!(matches!(
        w.execute(&h, None, "owner"),
        Err(A2pError::Provider(_))
    ));
    assert!(matches!(
        w.execute(&h, None, "owner"),
        Err(A2pError::InFlight("brand"))
    ));
    assert_eq!(f.calls().len(), 1);
    // Released again later, an ok run goes through once.
    age(&r);
    w.release(A2pStep::Brand, 1, "owner").unwrap();
    let ok = fake(false);
    let (w, _) = a2p(&r, Some(ok.clone()));
    let id = w.execute(&h, None, "owner").unwrap();
    assert_eq!(w.execute(&h, None, "owner").unwrap(), id);
    assert_eq!(ok.calls().len(), 1);
    age(&r);
    assert!(w.stuck().unwrap().is_empty(), "executed claim is not stuck");
}

#[test]
fn confirm_keeps_it_refused_and_resolutions_are_insert_only() {
    let r = rig();
    let h = stuck_brand(&r);
    age(&r);
    let ok = fake(false);
    let (w, seen) = a2p(&r, Some(ok.clone()));
    let bad = w
        .confirm(A2pStep::Brand, 0, "has space", "owner")
        .unwrap_err();
    assert!(matches!(bad, A2pError::Invalid(_)), "{bad:?}");
    w.confirm(A2pStep::Brand, 0, "brand-7777", "owner").unwrap();
    assert!(seen
        .lock()
        .unwrap()
        .iter()
        .any(|a| a.starts_with("sms.a2p_confirmed")));
    let p = &w.plans().unwrap()[0];
    assert_eq!(
        (p.state, p.resource_id.as_str()),
        (A2pEvent::Executed, "brand-7777")
    );
    assert_eq!(w.execute(&h, None, "owner").unwrap(), "brand-7777");
    let e = w.release(A2pStep::Brand, 0, "owner").unwrap_err();
    assert!(matches!(e, A2pError::NotStuck), "{e:?}");
    let mut b2 = brand();
    b2.display_name = "Nocturne Two".into();
    let h2 = w.plan(A2pStep::Brand, &b2, None, "owner").unwrap().hash;
    w.approve(&h2, "owner").unwrap();
    let e = w.execute(&h2, None, "owner").unwrap_err();
    assert!(matches!(e, A2pError::Order { .. }), "{e:?}");
    assert!(ok.calls().is_empty(), "no provider call after confirm");
    let up = "UPDATE sms_a2p_resolutions SET outcome = 'released'";
    let del = "DELETE FROM sms_a2p_resolutions";
    for q in [up, del] {
        assert!(r.store.write(|t| t.execute(q, [])).is_err(), "{q}");
    }
}
