//! G9-SPEND-ADAPTER: genart's budget runs on the real ledger (temp-dir database only).
//! Zero cap refuses and holds nothing; with a test cap, reserve -> commit lands in
//! ledger_entries, and a failed call's release leaves a `released` row at $0.
#![cfg(feature = "genart")]

use std::sync::Arc;

use genart::budget::{art_scope, hint, Spend, SpendError};
use lilith_ledger::StoreLedger;
use lilith_store::Store;
use lilithd::wire::genart_spend::LedgerSpend;

fn fixture() -> (tempfile::TempDir, Store, LedgerSpend) {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.sqlite");
    lilith_ledger::install(&db).unwrap();
    let store = Store::open(&db).unwrap();
    let spend = LedgerSpend::new(Arc::new(StoreLedger::new(store.clone())));
    (dir, store, spend)
}

/// Test setup only: an owner-set month cap row (code never writes caps).
fn month_cap(store: &Store, scope: &str, micros: i64) {
    store
        .write(|c| {
            c.execute(
                "INSERT INTO ledger_caps (scope, period, cap_micros, set_ms, set_by)
                 VALUES (?1, 'month', ?2, 0, 'test')",
                (scope, micros),
            )
        })
        .unwrap();
}

fn rows(store: &Store) -> Vec<(String, String, String, i64)> {
    store
        .read(|c| {
            c.all(
                "SELECT plugin, provider, status, micros FROM ledger_entries ORDER BY created_ms, id",
                [],
            )
        })
        .unwrap()
}

fn caps(store: &Store) -> i64 {
    let (n,): (i64,) = store
        .read(|c| c.one("SELECT COUNT(*) FROM ledger_caps", []))
        .unwrap();
    n
}

#[test]
fn zero_cap_refuses_with_the_raise_hint_and_holds_nothing() {
    let (_d, store, spend) = fixture();
    let scope = art_scope("nocturne");
    for out in [
        spend.check(&scope, 40_000).map(|_| String::new()),
        spend.reserve(&scope, "nocturne-images", 40_000),
    ] {
        let Err(SpendError::Cap(c)) = out else {
            panic!("expected a cap refusal, got {out:?}");
        };
        assert_eq!(
            (c.scope.as_str(), c.period, c.cap_micros),
            (scope.as_str(), "month", 0)
        );
        assert_eq!(c.asked_micros, 40_000);
        let h = hint(&c);
        assert!(
            h.contains("capped at $0") && h.contains("Admin > Budgets"),
            "{h}"
        );
    }
    assert!(rows(&store).is_empty(), "a refusal must hold nothing");
    assert_eq!(caps(&store), 0, "no cap is created by code");
}

#[test]
fn reserve_commit_lands_in_the_ledger_and_failure_releases() {
    let (_d, store, spend) = fixture();
    let scope = art_scope("nocturne");
    month_cap(&store, &scope, 100_000);
    spend.check(&scope, 60_000).unwrap();
    let ok = spend.reserve(&scope, "nocturne-images", 60_000).unwrap();
    spend.commit(&ok, 60_000).unwrap();
    let failed = spend.reserve(&scope, "nocturne-text", 30_000).unwrap();
    spend.release(&failed).unwrap();
    let r = rows(&store);
    assert_eq!(r.len(), 2, "{r:?}");
    assert!(r.contains(&(
        "genart".into(),
        "nocturne-images".into(),
        "committed".into(),
        60_000
    )));
    assert!(r.contains(&(
        "genart".into(),
        "nocturne-text".into(),
        "released".into(),
        0
    )));
    // 60k committed of 100k: 50k more would pass the cap, refused with the spend shown.
    let Err(SpendError::Cap(c)) = spend.reserve(&scope, "nocturne-images", 50_000) else {
        panic!("expected over-cap refusal");
    };
    assert_eq!((c.cap_micros, c.spent_micros), (100_000, 60_000));
    assert!(spend.check(&scope, 40_000).is_ok());
    assert_eq!(caps(&store), 1, "the cap is never raised by code");
}

#[test]
fn settling_twice_or_a_bad_id_is_a_ledger_error() {
    let (_d, store, spend) = fixture();
    let scope = art_scope("nocturne");
    month_cap(&store, &scope, 100_000);
    let id = spend.reserve(&scope, "nocturne-images", 10_000).unwrap();
    spend.release(&id).unwrap();
    assert!(matches!(
        spend.commit(&id, 10_000),
        Err(SpendError::Ledger(_))
    ));
    assert!(matches!(
        spend.release("not-a-hold"),
        Err(SpendError::Ledger(_))
    ));
    let id = spend.reserve(&scope, "nocturne-images", 10_000).unwrap();
    assert!(
        matches!(spend.commit(&id, 20_000), Err(SpendError::Ledger(_))),
        "over the hold"
    );
}
