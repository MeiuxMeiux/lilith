//! Fail-closed paths: wrong master key, tampered or swapped rows.

use lilith_store::Store;

use crate::tests::{Fx, VALUE};
use crate::{MasterKey, Vault, VaultError};

#[test]
fn wrong_master_key_fails_closed() {
    let fx = Fx::new();
    fx.vault().put("nocturne.mail", VALUE.as_bytes()).unwrap();
    let other = tempfile::tempdir().unwrap();
    let wrong = MasterKey::load_or_create(other.path()).unwrap().0;
    let e = Vault::open(Store::open(&fx.db).unwrap(), wrong).unwrap_err();
    assert!(matches!(e, VaultError::WrongMasterKey), "{e}");
}

#[test]
fn tampered_or_swapped_rows_fail_closed() {
    let fx = Fx::new();
    let v = fx.vault();
    v.put("a", VALUE.as_bytes()).unwrap();
    v.put("b", b"nocturne-b-value-123456").unwrap();
    let s = Store::open(&fx.db).unwrap();
    // Move b's sealed value onto a: the AAD (id) no longer matches.
    s.write(|c| {
        let q = "SELECT nonce, ciphertext FROM vault_secrets WHERE name = 'b'";
        let (n, ct) = c.one::<(Vec<u8>, Vec<u8>)>(q, [])?;
        let u = "UPDATE vault_secrets SET nonce = ?1, ciphertext = ?2 WHERE name = 'a'";
        c.execute(u, lilith_store::params![n, ct])
    })
    .unwrap();
    let e = v.use_secret(&v.handle("a").unwrap(), |_| ()).unwrap_err();
    assert!(matches!(e, VaultError::Tampered), "{e}");
    s.write(|c| {
        c.execute(
            "UPDATE vault_secrets SET ciphertext = x'00' WHERE name = 'b'",
            [],
        )
    })
    .unwrap();
    let e = v.use_secret(&v.handle("b").unwrap(), |_| ()).unwrap_err();
    assert!(matches!(e, VaultError::Tampered), "{e}");
}
