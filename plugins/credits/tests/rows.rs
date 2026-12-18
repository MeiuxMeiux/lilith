//! Every credits_ table is append-only: deletes fail on all of them (trigger), grants,
//! draws and entitlements never change, and a hold's status moves once.

mod common;

use common::{ada, quiet, rig, spend};
use lilith_plugin_credits::Source;
use lilith_store::Store;

fn w(s: &Store, sql: &str) -> lilith_store::Result<usize> {
    s.write(|c| c.execute(sql, []))
}

#[test]
fn deletes_fail_on_every_credits_table() {
    let r = rig(quiet());
    let c = &r.credits;
    c.purchase(&ada(), "nocturne-order-1", 5, None).unwrap();
    c.entitle(
        &ada(),
        "nocturne.studio",
        Source::Admin,
        None,
        "nocturne-admin",
    )
    .unwrap();
    let _h = c.reserve(&spend(&ada(), 2)).unwrap();
    for table in ["grants", "holds", "draws", "entitlements"] {
        let sql = format!("DELETE FROM credits_{table} WHERE 1 = 1");
        let e = w(&r.store, &sql).expect_err(&sql);
        assert!(e.to_string().contains("credits"), "{table}: {e}");
    }
    assert_eq!(c.balance(&ada()).unwrap(), 3);
}

#[test]
fn rows_are_immutable_except_one_status_move() {
    let r = rig(quiet());
    let c = &r.credits;
    c.purchase(&ada(), "nocturne-order-1", 5, None).unwrap();
    c.entitle(
        &ada(),
        "nocturne.studio",
        Source::Admin,
        None,
        "nocturne-admin",
    )
    .unwrap();
    let h = c.reserve(&spend(&ada(), 2)).unwrap();
    for sql in [
        "UPDATE credits_grants SET units = 500 WHERE units > 0",
        "UPDATE credits_draws SET units = 1 WHERE units > 0",
        "UPDATE credits_entitlements SET action = 'revoke' WHERE seq > 0",
        "UPDATE credits_holds SET units = 1 WHERE units > 0",
    ] {
        assert!(w(&r.store, sql).is_err(), "{sql}");
    }
    c.settle(h.id).unwrap();
    let back = "UPDATE credits_holds SET status = 'reserved' WHERE units > 0";
    assert!(w(&r.store, back).is_err());
    let again = "UPDATE credits_holds SET status = 'released' WHERE units > 0";
    assert!(w(&r.store, again).is_err());
    assert_eq!(c.balance(&ada()).unwrap(), 3);
}
