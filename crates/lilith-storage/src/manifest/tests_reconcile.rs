//! Reconcile tests: 24 h limit with an injected clock, owner force, drift, no deletes.

use super::tests::{add, fx};
use super::*;
use crate::ObjectStore;
use lilith_store::params;

const T0: i64 = 1_800_000_000_000;

#[test]
fn second_reconcile_within_a_day_is_refused() {
    let f = fx();
    add(&f, b"cover", T0);
    let d = f
        .index
        .reconcile("media", &f.bucket, &Trigger::Scheduled, T0)
        .unwrap();
    assert_eq!((d.checked, d.forced), (1, false));
    let again = f
        .index
        .reconcile("media", &f.bucket, &Trigger::Scheduled, T0 + 3_600_000);
    match again {
        Err(ManifestError::TooSoon {
            last_ms, next_ms, ..
        }) => {
            assert_eq!((last_ms, next_ms), (T0, T0 + RECONCILE_INTERVAL_MS));
        }
        other => panic!("expected TooSoon, got {other:?}"),
    }
    let later = T0 + RECONCILE_INTERVAL_MS;
    assert!(f
        .index
        .reconcile("media", &f.bucket, &Trigger::Scheduled, later)
        .is_ok());
}

#[test]
fn owner_force_runs_and_is_logged() {
    let f = fx();
    add(&f, b"cover", T0);
    f.index
        .reconcile("media", &f.bucket, &Trigger::Scheduled, T0)
        .unwrap();
    let force = Trigger::Forced(OwnerForce::new("owner-nocturne").unwrap());
    let d = f
        .index
        .reconcile("media", &f.bucket, &force, T0 + 60_000)
        .unwrap();
    assert!(d.forced);
    let log: Vec<(i64, i64, Option<String>)> = f
        .index
        .store
        .read(|c| {
            c.all(
                "SELECT at_ms, forced, actor FROM storage_reconciles ORDER BY id",
                params![],
            )
        })
        .unwrap();
    assert_eq!(
        log,
        vec![
            (T0, 0, None),
            (T0 + 60_000, 1, Some("owner-nocturne".into()))
        ]
    );
    assert!(OwnerForce::new(" ").is_err());
    // A forced run still counts as the latest run for the scheduled limit.
    let r = f
        .index
        .reconcile("media", &f.bucket, &Trigger::Scheduled, T0 + 120_000);
    assert!(matches!(r, Err(ManifestError::TooSoon { .. })));
}

#[test]
fn drift_is_reported_never_deleted() {
    let f = fx();
    let gone = add(&f, b"will vanish", T0);
    let kept = add(&f, b"stays", T0);
    let resized = add(&f, b"short", T0);
    f.bucket.delete(&gone).unwrap();
    f.bucket.put(&resized, b"much longer now").unwrap();
    let before = f.bucket.ops();
    let d = f
        .index
        .reconcile("media", &f.bucket, &Trigger::Scheduled, T0)
        .unwrap();
    assert_eq!(d.checked, 3);
    assert_eq!(d.missing, vec![gone.to_string()]);
    assert_eq!(d.size_mismatch, vec![resized.to_string()]);
    let after = f.bucket.ops();
    assert_eq!(after.heads - before.heads, 3, "one head per recorded row");
    assert_eq!(
        after.class_a, before.class_a,
        "reconcile never writes or deletes"
    );
    assert!(f.bucket.head(&kept).unwrap().is_some());
    let rows: (i64,) = f
        .index
        .store
        .read(|c| c.one("SELECT COUNT(*) FROM storage_objects", params![]))
        .unwrap();
    assert_eq!(rows.0, 3, "database rows are kept");
}

#[test]
fn reconcile_log_is_append_only() {
    let f = fx();
    f.index
        .reconcile("media", &f.bucket, &Trigger::Scheduled, T0)
        .unwrap();
    let upd = f.index.store.write(|c| {
        c.execute(
            "UPDATE storage_reconciles SET at_ms = 0 WHERE id = 1",
            params![],
        )
    });
    assert!(upd.is_err());
}
