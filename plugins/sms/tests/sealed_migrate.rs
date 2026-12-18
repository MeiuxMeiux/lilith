//! W5-11c migration from a W5-11b-shaped database (0001 only, plaintext opt-outs and
//! outbox rows): after 0002 every opt-out stays effective (copied forward in order before
//! any new revision), legacy outbox rows gain sealed side rows, new revisions win, and the
//! copy runs once. Legacy plaintext rows are kept (their tables refuse UPDATE).

use crate::common;

use std::sync::atomic::AtomicU64;
use std::sync::Arc;

use common::sealer::MemSealer;
use common::*;
use lilith_ledger::{ManualClock, StoreLedger};
use lilith_plugin_sms::{FakeProvider, Outgoing, Refusal, SmsError, SmsPlugin, PLUGIN};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::Store;

const A: &str = "+15550100011"; // out
const B: &str = "+15550100012"; // out, then in
const C: &str = "+15550100013"; // in, then out

fn migrations(upto: u32) -> Vec<Migration> {
    SmsPlugin
        .migrations()
        .iter()
        .filter(|m| m.version <= upto)
        .map(|m| Migration::new(PLUGIN, m.version, m.sql).unwrap())
        .collect()
}

/// A temp DB at 0001 with legacy plaintext rows, then migrated to the current version.
fn legacy_rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("sms.sqlite3");
    migrate::run(&db, &migrations(1)).unwrap();
    {
        let store = Store::open(&db).unwrap();
        store
            .write(|t| {
                let q = "INSERT INTO sms_optouts (number, action, source, word, set_ms)
                         VALUES (?1, ?2, 'keyword', '', ?3)";
                for (i, (n, a)) in [(A, "out"), (B, "out"), (C, "in"), (B, "in"), (C, "out")]
                    .into_iter()
                    .enumerate()
                {
                    t.execute(q, (n, a, i64::try_from(i).unwrap()))?;
                }
                t.execute(
                    "INSERT INTO sms_outbox (idem_key, to_number, purpose, body, status,
                     provider_id, created_ms, updated_ms)
                     VALUES ('legacy-sent', ?1, 'alerts', 'Nocturne', 'sent', 'p1', 1, 1)",
                    [A],
                )
                .map(|_| ())
            })
            .unwrap();
    }
    migrate::run(&db, &migrations(u32::MAX)).unwrap();
    lilith_ledger::install(&db).unwrap();
    let store = Store::open(&db).unwrap();
    let ledger = StoreLedger::with_clock(store.clone(), Arc::new(ManualClock::at(NOW)));
    Rig {
        dir,
        store,
        fake: Arc::new(FakeProvider::new(ACCOUNT, &[LABEL])),
        clock: Arc::new(AtomicU64::new(NOW)),
        ledger,
        sealer: Arc::new(MemSealer::new()),
    }
}

fn to(key: &str, number: &str) -> Outgoing {
    Outgoing {
        to: number.into(),
        ..msg(key)
    }
}

fn count(r: &Rig, q: &str) -> i64 {
    r.store.read(|t| t.one::<(i64,)>(q, [])).unwrap().0
}

#[test]
fn legacy_plaintext_optouts_stay_effective_after_0002() {
    let r = legacy_rig();
    let s = r.ready();
    for n in [A, C] {
        let e = s.send(&to(&format!("to-{n}"), n)).unwrap_err();
        assert!(
            matches!(e, SmsError::Refused(Refusal::OptedOut)),
            "{n}: {e}"
        );
    }
    s.send(&to("to-b", B)).unwrap();
    assert_eq!(r.fake.count(), 1);
    assert_eq!(count(&r, "SELECT COUNT(*) FROM sms_optouts_sealed"), 5);
    assert_eq!(
        count(&r, "SELECT COUNT(*) FROM sms_outbox_to"),
        4,
        "legacy + 3 new"
    );
    let listed = s.optouts(50, 0).unwrap();
    let mut masked: Vec<_> = listed
        .iter()
        .map(|l| (l.masked.clone(), l.action.clone()))
        .collect();
    masked.sort();
    let want = [("***0011", "out"), ("***0012", "in"), ("***0013", "out")];
    let want: Vec<_> = want
        .iter()
        .map(|(m, a)| (m.to_string(), a.to_string()))
        .collect();
    assert_eq!(masked, want);
    // A new revision (START from A) wins over the copied legacy rows; the copy ran once.
    s.send(&to("noop", B)).unwrap();
    assert_eq!(count(&r, "SELECT COUNT(*) FROM sms_optouts_sealed"), 5);
    let p = params(A, "START");
    let url = "https://nocturne.example/p/sms/inbound";
    let sig = lilith_plugin_sms::sig::sign(SECRET, url, &p);
    let wh = lilith_plugin_sms::Webhook {
        url,
        params: &p,
        signature: Some(&sig),
    };
    s.inbound(
        &|m| lilith_plugin_sms::sig::tag_with(SECRET, m),
        &wh,
        |_| Ok(()),
    )
    .unwrap();
    s.send(&to("a-again", A)).unwrap();
    // Legacy plaintext rows are kept (UPDATE refused, nothing removed), now ignored.
    assert_eq!(count(&r, "SELECT COUNT(*) FROM sms_optouts"), 5);
}
