//! SMS-A2P-SEC-1: the step is claimed in the DB before the provider call. Concurrent runs
//! submit once; a submit whose `executed` write failed is never resubmitted (operator
//! reconciles); claims are insert-only.
use crate::common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::time::Duration;

use common::a2p::{a2p, brand};
use common::{rig, Rig};
use lilith_ledger::prices::Prices;
use lilith_plugin_sms::{A2p, A2pError, A2pEvent, A2pProvider, A2pStep, DryRun, FakeA2p};
use lilith_store::AuditSink;

/// Counts submits and holds each one long enough for every racer to pass the read-checks.
#[derive(Default)]
struct Slow(AtomicUsize);

impl A2pProvider for Slow {
    fn account(&self) -> String {
        common::ACCOUNT.into()
    }
    fn is_live(&self) -> bool {
        false
    }
    fn submit(&self, _: &DryRun) -> Result<String, String> {
        let n = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::sleep(Duration::from_millis(50));
        Ok(format!("brand-0000{n}"))
    }
}

/// A wizard on `r` (built per request, like the route) whose audit sink refuses
/// `sms.a2p_executed` when `break_executed`.
fn wizard(r: &Rig, p: Arc<dyn A2pProvider>, break_executed: bool) -> A2p {
    let sink: AuditSink = Arc::new(move |_, e| match break_executed {
        true if e.action == "sms.a2p_executed" => {
            Err(lilith_store::Error::Refused("disk full".into()))
        }
        _ => Ok(()),
    });
    let c = r.clock.clone();
    let clock = Arc::new(move || c.load(Ordering::SeqCst));
    let ledger = Arc::new(r.ledger.clone());
    let cfg = common::config();
    A2p::new(
        r.walled().with_audit(sink),
        Some(p),
        ledger,
        cfg,
        Prices::builtin(),
        clock,
    )
}

fn approved_brand(r: &Rig) -> String {
    let (w, _) = a2p(r, Some(Arc::new(FakeA2p::new(common::ACCOUNT))));
    let b = w.plan(A2pStep::Brand, &brand(), None, "owner").unwrap();
    w.approve(&b.hash, "owner").unwrap();
    b.hash
}

fn claims(r: &Rig) -> i64 {
    let sql = "SELECT COUNT(*) FROM sms_a2p_claims";
    r.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
}

#[test]
fn concurrent_runs_submit_exactly_once() {
    let r = rig();
    let hash = approved_brand(&r);
    let slow = Arc::new(Slow::default());
    const N: usize = 8;
    let gate = Barrier::new(N);
    let outs: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..N)
            .map(|_| {
                let w = wizard(&r, slow.clone(), false);
                let (gate, hash) = (&gate, &hash);
                s.spawn(move || {
                    gate.wait();
                    w.execute(hash, None, "owner")
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(
        slow.0.load(Ordering::SeqCst),
        1,
        "exactly one provider call"
    );
    let ok: Vec<_> = outs.iter().filter_map(|o| o.as_ref().ok()).collect();
    assert!(!ok.is_empty() && ok.iter().all(|id| *id == "brand-00001"));
    for e in outs.iter().filter_map(|o| o.as_ref().err()) {
        assert!(matches!(e, A2pError::InFlight("brand")), "loser: {e:?}");
    }
    assert_eq!(claims(&r), 1);
}

#[test]
fn provider_ok_then_event_write_fails_is_never_resubmitted() {
    let r = rig();
    let hash = approved_brand(&r);
    let slow = Arc::new(Slow::default());
    let e = wizard(&r, slow.clone(), true).execute(&hash, None, "owner");
    assert!(matches!(e, Err(A2pError::Store(_))), "{e:?}");
    assert_eq!(slow.0.load(Ordering::SeqCst), 1);
    let w = wizard(&r, slow.clone(), false);
    assert_eq!(w.plans().unwrap()[0].state, A2pEvent::Approved);
    let e = w.execute(&hash, None, "owner").unwrap_err();
    assert!(matches!(e, A2pError::InFlight("brand")), "retry: {e:?}");
    assert_eq!(slow.0.load(Ordering::SeqCst), 1, "one call total");
}

#[test]
fn failed_provider_keeps_the_claim_and_claims_are_insert_only() {
    let r = rig();
    let hash = approved_brand(&r);
    let failing = Arc::new(FakeA2p::new(common::ACCOUNT).failing());
    let e = wizard(&r, failing.clone(), false).execute(&hash, None, "owner");
    assert!(matches!(e, Err(A2pError::Provider(_))), "{e:?}");
    let e = wizard(&r, failing.clone(), false).execute(&hash, None, "owner");
    assert!(
        matches!(e, Err(A2pError::InFlight(_))),
        "outcome unknown: {e:?}"
    );
    assert_eq!(failing.calls().len(), 1);
    let up = r
        .store
        .write(|t| t.execute("UPDATE sms_a2p_claims SET by_who = 'x'", []));
    let del = r
        .store
        .write(|t| t.execute("DELETE FROM sms_a2p_claims", []));
    assert!(up.is_err() && del.is_err());
    assert_eq!(claims(&r), 1);
}
