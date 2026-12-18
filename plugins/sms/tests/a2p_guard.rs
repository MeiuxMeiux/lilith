//! W5-09 execution guards: stale plans, no provider, another account, provider failure
//! (no executed row), and insert-only event rows.
use crate::common;

use std::sync::Arc;

use common::a2p::{a2p, brand};
use common::rig;
use lilith_plugin_sms::{A2pError, A2pEvent, A2pStep, FakeA2p};

fn fake() -> Arc<FakeA2p> {
    Arc::new(FakeA2p::new(common::ACCOUNT))
}

#[test]
fn stale_unwired_mismatch_and_failure() {
    let r = rig();
    let (w, _) = a2p(&r, None);
    let b = w.plan(A2pStep::Brand, &brand(), None, "owner").unwrap();
    w.approve(&b.hash, "owner").unwrap();
    assert!(matches!(
        w.execute(&b.hash, None, "owner"),
        Err(A2pError::NotWired)
    ));
    assert!(matches!(
        w.approve(&"0".repeat(64), "owner"),
        Err(A2pError::NoPlan)
    ));
    let (w, _) = a2p(&r, Some(Arc::new(FakeA2p::new("acct-other"))));
    assert!(matches!(
        w.execute(&b.hash, None, "owner"),
        Err(A2pError::AccountMismatch)
    ));
    let failing = Arc::new(FakeA2p::new(common::ACCOUNT).failing());
    let (w, _) = a2p(&r, Some(failing));
    assert!(matches!(
        w.execute(&b.hash, None, "owner"),
        Err(A2pError::Provider(_))
    ));
    assert_eq!(w.plans().unwrap()[0].state, A2pEvent::Approved);
    let mut moved = common::config();
    moved.account = "acct-moved".into();
    let w = lilith_plugin_sms::A2p::new(
        r.walled(),
        Some(fake()),
        Arc::new(r.ledger.clone()),
        moved,
        lilith_ledger::prices::Prices::builtin(),
        Arc::new(|| common::NOW),
    );
    assert!(matches!(w.approve(&b.hash, "owner"), Err(A2pError::Stale)));
}

#[test]
fn events_are_insert_only() {
    let r = rig();
    let (w, _) = a2p(&r, Some(fake()));
    w.plan(A2pStep::Brand, &brand(), None, "owner").unwrap();
    let up = r
        .store
        .write(|t| t.execute("UPDATE sms_a2p_events SET body = '{}'", []));
    let del = r
        .store
        .write(|t| t.execute("DELETE FROM sms_a2p_events", []));
    assert!(up.is_err() && del.is_err());
}
