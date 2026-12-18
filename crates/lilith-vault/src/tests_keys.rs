//! Key versions: rotation, re-wrap, append-only rows.

use lilith_store::Store;

use crate::tests::{Fx, VALUE};

fn version_of(s: &Store, name: &str) -> u32 {
    let q = "SELECT key_version FROM vault_secrets WHERE name = ?1";
    s.read(|c| c.one::<(u32,)>(q, [name])).unwrap().0
}

#[test]
fn rotate_then_rewrap_keeps_every_secret() {
    let fx = Fx::new();
    let v = fx.vault();
    let s = Store::open(&fx.db).unwrap();
    v.put("old", VALUE.as_bytes()).unwrap();
    assert_eq!(v.key_version().unwrap(), 1);
    assert_eq!(v.rotate().unwrap(), 2);
    // Old secret still opens under v1; new writes use v2.
    let old = v.handle("old").unwrap();
    assert!(v.use_secret(&old, |b| b == VALUE.as_bytes()).unwrap());
    assert_eq!(
        v.put("new", b"nocturne-new-value-42").unwrap().key_version,
        2
    );
    assert_eq!(version_of(&s, "old"), 1);
    let fp = v.meta("old").unwrap().unwrap().fingerprint;
    // Re-wrap moves old rows up, in place, and is idempotent.
    assert_eq!(v.rewrap().unwrap(), 1);
    assert_eq!(v.rewrap().unwrap(), 0);
    assert_eq!(version_of(&s, "old"), 2);
    assert!(v.use_secret(&old, |b| b == VALUE.as_bytes()).unwrap());
    assert_eq!(v.meta("old").unwrap().unwrap().fingerprint, fp);
    // Nothing deleted: both key versions and both rows remain; reopen still works.
    let n = |q: &str| s.read(|c| c.one::<(i64,)>(q, [])).unwrap().0;
    assert_eq!(n("SELECT COUNT(*) FROM vault_keys"), 2);
    assert_eq!(n("SELECT COUNT(*) FROM vault_secrets"), 2);
    drop(v);
    let v = fx.vault();
    assert_eq!(v.key_version().unwrap(), 2);
    assert!(v
        .use_secret(&v.handle("new").unwrap(), |b| b.len() == 21)
        .unwrap());
}

#[test]
fn rows_are_never_deleted_and_versions_never_drop() {
    let fx = Fx::new();
    let v = fx.vault();
    v.put("a", VALUE.as_bytes()).unwrap();
    v.rotate().unwrap();
    v.rewrap().unwrap();
    let s = Store::open(&fx.db).unwrap();
    let refused = |sql: &str| s.write(|c| c.execute(sql, [])).is_err();
    assert!(refused("DELETE FROM vault_secrets WHERE name = 'a'"));
    assert!(refused("DELETE FROM vault_keys WHERE version = 1"));
    assert!(refused(
        "UPDATE vault_keys SET created_ms = 0 WHERE version = 1"
    ));
    assert!(refused(
        "UPDATE vault_secrets SET key_version = 1 WHERE name = 'a'"
    ));
    assert!(refused(
        "UPDATE vault_secrets SET name = 'b' WHERE name = 'a'"
    ));
}
