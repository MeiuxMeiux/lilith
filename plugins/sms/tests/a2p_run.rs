//! W5-09 execution: approved plans run only against the fake; each plan created,
//! approved and executed leaves an event row and an audit row; a live provider under
//! the default $0 cap is refused before it is called.
use crate::common;

use std::sync::Arc;

use common::a2p::{a2p, brand, campaign, fund_live};
use common::rig;
use lilith_plugin_sms::{A2pError, A2pEvent, A2pStep, FakeA2p};

fn count(r: &common::Rig, sql: &str) -> i64 {
    r.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
}

fn fake() -> Arc<FakeA2p> {
    Arc::new(FakeA2p::new(common::ACCOUNT))
}

#[test]
fn brand_then_campaign_on_the_fake_with_audit() {
    let r = rig();
    let f = fake();
    let (w, seen) = a2p(&r, Some(f.clone()));
    let b = w.plan(A2pStep::Brand, &brand(), None, "owner").unwrap();
    w.plan(A2pStep::Brand, &brand(), None, "owner").unwrap(); // same plan: no new row
    assert!(matches!(
        w.execute(&b.hash, None, "owner"),
        Err(A2pError::NotApproved)
    ));
    let c = w
        .plan(A2pStep::Campaign, &brand(), Some(&campaign()), "owner")
        .unwrap();
    w.approve(&c.hash, "owner").unwrap();
    let e = w.execute(&c.hash, None, "owner").unwrap_err();
    assert!(
        matches!(
            e,
            A2pError::Order {
                why: "brand first",
                ..
            }
        ),
        "{e:?}"
    );
    w.approve(&b.hash, "owner").unwrap();
    assert_eq!(
        w.execute(&b.hash, None, "owner").unwrap(),
        "fake-brand-0001"
    );
    assert_eq!(
        w.execute(&b.hash, None, "owner").unwrap(),
        "fake-brand-0001"
    ); // no resubmit
    assert_eq!(
        w.execute(&c.hash, None, "owner").unwrap(),
        "fake-campaign-0002"
    );
    let calls = f.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        (calls[0].endpoint, &calls[0].body),
        ("/a2p/brands", &b.body)
    );
    assert_eq!(
        (calls[1].endpoint, &calls[1].body),
        ("/a2p/campaigns", &c.body)
    );
    let states: Vec<_> = w
        .plans()
        .unwrap()
        .iter()
        .map(|p| (p.step, p.state))
        .collect();
    assert_eq!(
        states,
        [
            (A2pStep::Brand, A2pEvent::Executed),
            (A2pStep::Campaign, A2pEvent::Executed)
        ]
    );
    let acts: Vec<String> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|s| s.split(' ').next().unwrap().into())
        .collect();
    assert_eq!(
        acts,
        [
            "sms.a2p_created",
            "sms.a2p_created",
            "sms.a2p_approved",
            "sms.a2p_approved",
            "sms.a2p_executed",
            "sms.a2p_executed"
        ]
    );
    assert!(seen.lock().unwrap()[1].contains("cost 15000000+10000000/mo"));
    assert_eq!(count(&r, "SELECT COUNT(*) FROM sms_a2p_events"), 6);
}

#[test]
fn zero_cap_refuses_live_before_any_call() {
    let r = rig();
    let f = Arc::new(FakeA2p::new(common::ACCOUNT).claiming_live());
    let (w, seen) = a2p(&r, Some(f.clone()));
    let b = w.plan(A2pStep::Brand, &brand(), None, "owner").unwrap();
    w.approve(&b.hash, "owner").unwrap();
    let e = w.execute(&b.hash, None, "owner").unwrap_err();
    assert!(matches!(e, A2pError::Budget(_)), "$0 cap: {e:?}");
    assert!(f.calls().is_empty());
    fund_live(&r, 50_000_000);
    let e = w.execute(&b.hash, None, "owner").unwrap_err();
    assert!(
        matches!(e, A2pError::KeeperOnly),
        "cap alone is not enough: {e:?}"
    );
    assert!(f.calls().is_empty());
    let sql = "SELECT COUNT(*) FROM ledger_entries WHERE scope = 'sms:a2p' AND status = 'held'";
    assert_eq!(count(&r, sql), 0, "the hold is released");
    let sql = "SELECT COUNT(*) FROM ledger_entries WHERE scope = 'sms:a2p' AND status = 'released'";
    assert_eq!(count(&r, sql), 1);
    assert!(!seen
        .lock()
        .unwrap()
        .iter()
        .any(|s| s.starts_with("sms.a2p_executed")));
}
