//! W1-06a: boot's egress and the plugin host's egress are two instances over ONE
//! DB-backed ledger (egress keeps no spend state), so spend through either counts
//! against the same cap. Replay never leaves the process, so its holds are released
//! (`sent = false`); a committed spend is what a live send settles. No network.
#![cfg(feature = "mail")]

use crate::rig;

use std::path::Path;

use lilith_egress::{Ledger, Method, Request};
use lilith_ledger::{CapAudit, CapChange, Period};
use lilith_plugin_mail::send::{postmark, CAP_BROADCAST};
use lilith_store::Conn;
use rig::{rig, Rig};

const FIXTURE: &str = "POST_api.postmarkapp.com_email-10acead4e72e82ce.http";
const CENT_MICROS: u64 = 10_000;

/// The cap row itself is what this test needs; cap audit is covered in budgets tests.
struct Quiet;
impl CapAudit for Quiet {
    fn record(&self, _: &Conn<'_>, _: &CapChange<'_>) -> lilith_store::Result<()> {
        Ok(())
    }
}

fn broadcast() -> Request {
    let mut r = Request::get(CAP_BROADCAST, &postmark::url());
    r.method = Method::POST;
    r.body = Some(b"{}".to_vec());
    r
}

/// Fixture copied into the rig's temp dir; owner + step-up raises the cap to 1 cent.
fn one_cent_rig() -> Rig {
    let r = rig();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/mail/tests/fixtures");
    let dst = r.dir.path().join("fixtures");
    std::fs::create_dir_all(&dst).unwrap();
    std::fs::copy(src.join(FIXTURE), dst.join(FIXTURE)).unwrap();
    let st = r.booted.state.clone();
    let who = r.step_up(&r.owner());
    let session = st.sessions.resolve(&st.store, &who.issued.token).unwrap();
    let proof = st.ledger.owner_step_up(&session).unwrap();
    st.ledger
        .owner_set_cap(&proof, CAP_BROADCAST, Period::Month, CENT_MICROS, &Quiet)
        .unwrap();
    r
}

fn entries(r: &Rig) -> Vec<(String,)> {
    let q = "SELECT status FROM ledger_entries WHERE scope = ?1 ORDER BY created_ms";
    r.booted
        .state
        .store
        .read(|c| c.all(q, [CAP_BROADCAST]))
        .unwrap()
}

#[tokio::test]
async fn spend_through_either_egress_counts_against_one_cap() {
    let r = one_cent_rig();
    let st = r.booted.state.clone();
    let (_, host) = r.booted.wiring.get().unwrap();
    let (boot_egress, host_egress) = (&r.booted.egress, &host.egress.0);

    // Both instances reserve in the same ledger table (replay: released, not spent).
    assert!(boot_egress.send(broadcast()).await.is_ok());
    assert!(host_egress.send(broadcast()).await.is_ok());
    let released = vec![("released".to_string(),); 2];
    assert_eq!(entries(&r), released, "one ledger table for both instances");

    // A live send settles as committed: one cent spent on the shared ledger.
    let hold = Ledger::reserve(st.ledger.as_ref(), CAP_BROADCAST, 1).unwrap();
    Ledger::settle(st.ledger.as_ref(), hold, true);
    assert_eq!(
        st.ledger.spent(CAP_BROADCAST, Period::Month).unwrap(),
        CENT_MICROS
    );

    for (name, e) in [("boot", boot_egress.as_ref()), ("host", host_egress)] {
        let err = e.send(broadcast()).await.unwrap_err().to_string();
        assert!(
            err.contains("cap"),
            "{name} egress sees the shared cap: {err}"
        );
    }
    let spent = st.ledger.spent(CAP_BROADCAST, Period::Month).unwrap();
    assert_eq!(spent, CENT_MICROS, "refusals add nothing; counted once");
}
