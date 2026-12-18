//! Tx-bound mode: SQL rides the host's transaction (rollback undoes it), checks are the
//! same, and denial rows queue until the host flushes after the transaction closed.

use lilith_store::Error as StoreError;

use crate::caps::tests::{Audit, Fx};
use crate::caps::{Deferred, Denied, DENIED_ACTION};

fn count(fx: &Fx) -> i64 {
    let sql = "SELECT COUNT(*) FROM nocturne_notes_items";
    fx.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
}

#[test]
fn bound_writes_follow_the_host_transaction() {
    let fx = Fx::new();
    let audit = Audit(fx.store.clone());
    let ctx = fx.ctx(&audit);
    assert!(!ctx.is_bound());
    let d = Deferred::new();
    let ins = "INSERT INTO nocturne_notes_items (body) VALUES ('kept?')";
    // Rolled back: nothing stays.
    let r: Result<(), _> = fx.store.write(|c| {
        let b = ctx.bound(c, &d);
        assert!(b.is_bound());
        assert_eq!(b.execute(ins, &[]).unwrap(), 1);
        let seen: Vec<(i64,)> = b.all("SELECT id FROM nocturne_notes_items", &[]).unwrap();
        assert_eq!(seen.len(), 1);
        Err(StoreError::Refused("dry run".into()))
    });
    assert!(r.is_err());
    assert_eq!(count(&fx), 0);
    // Committed: the row stays.
    fx.store
        .write(|c| {
            ctx.bound(c, &d).execute(ins, &[]).unwrap();
            Ok(())
        })
        .unwrap();
    assert_eq!(count(&fx), 1);
    assert!(fx.audit_rows().is_empty());
}

#[test]
fn bound_denials_survive_rollback_once_flushed() {
    let fx = Fx::new();
    let audit = Audit(fx.store.clone());
    let ctx = fx.ctx(&audit);
    let d = Deferred::new();
    let r: Result<(), _> = fx.store.write(|c| {
        let b = ctx.bound(c, &d);
        let e = b
            .execute("UPDATE nocturne_mail_outbox SET body = 'x'", &[])
            .unwrap_err();
        assert!(matches!(e.denied(), Some(Denied::Table(_))), "{e}");
        let e = b
            .execute(
                "CREATE INDEX nocturne_notes_ix ON nocturne_notes_items (body)",
                &[],
            )
            .unwrap_err();
        assert!(matches!(e.denied(), Some(Denied::Statement(_))), "{e}");
        Err(StoreError::Refused("dry run".into()))
    });
    assert!(r.is_err());
    // Nothing was written inside the transaction; both rows wait for the host.
    assert!(fx.audit_rows().is_empty());
    assert_eq!(d.len(), 2);
    assert_eq!(d.flush(&audit).unwrap(), 2);
    assert!(d.is_empty());
    let rows = fx.audit_rows();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|r| r.0 == "plugin:nocturne-notes"));
    assert!(rows.iter().all(|r| r.1 == DENIED_ACTION));
    assert!(rows[0].2.starts_with("table:") && rows[1].2.starts_with("statement:"));
    assert_eq!(d.flush(&audit).unwrap(), 0);
}

#[test]
fn bound_on_a_read_transaction_refuses_writes() {
    let fx = Fx::new();
    let audit = Audit(fx.store.clone());
    let ctx = fx.ctx(&audit);
    let d = Deferred::new();
    let ins = "INSERT INTO nocturne_notes_items (body) VALUES ('x')";
    let r = fx.store.read(|c| {
        assert!(ctx.bound(c, &d).execute(ins, &[]).is_err());
        Ok(())
    });
    assert!(r.is_ok());
    assert_eq!(count(&fx), 0);
    assert!(d.is_empty());
}
