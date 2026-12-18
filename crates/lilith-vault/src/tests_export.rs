//! BETA-SEC-V7: export wraps the master key under a passphrase (age scrypt); a backup
//! restored into a fresh temp dir opens with the restored key. Keys are runtime-only.

use std::os::unix::fs::PermissionsExt;

use lilith_store::Store;

use crate::tests::{Fx, VALUE};
use crate::{MasterKey, Vault, VaultError, MASTER_FILE};

// Fictional, runtime-only test passphrase.
const PASS: &str = "nocturne correct horse battery";
// Low scrypt work factor so debug test builds stay fast (production uses age's own).
const FAST: Option<u8> = Some(4);

#[test]
fn backup_restored_on_a_fresh_dir_opens_with_the_exported_key() {
    let fx = Fx::new();
    let v = fx.vault();
    let meta = v.put("mail/api_key", VALUE.as_bytes()).unwrap();
    let file = fx.master().export_at(PASS, FAST).unwrap();
    assert!(file.starts_with(b"age-encryption.org/v1\n"), "an age file");
    let raw = std::fs::read(fx.dir.path().join(MASTER_FILE)).unwrap();
    assert!(
        !file.windows(raw.len()).any(|w| w == raw),
        "key bytes not in clear"
    );
    // The backup: an SQLite snapshot of the database only (no vault.master).
    let fresh = tempfile::tempdir().unwrap();
    let db = fresh.path().join("nocturne.sqlite");
    let c = rusqlite::Connection::open(&fx.db).unwrap();
    c.execute("VACUUM INTO ?1", [db.to_str().unwrap()]).unwrap();
    drop(c);
    assert!(
        MasterKey::load(fresh.path()).is_err(),
        "fresh dir has no key"
    );
    let key = MasterKey::restore(fresh.path(), &file, PASS).unwrap();
    assert_eq!(key.fingerprint(), fx.master().fingerprint());
    let path = fresh.path().join(MASTER_FILE);
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let restored = Vault::open(Store::open(&db).unwrap(), key).unwrap();
    let h = restored.handle("mail/api_key").unwrap();
    let same = restored.use_secret(&h, |b| b == VALUE.as_bytes()).unwrap();
    assert!(same, "secret opens with the restored key");
    let m = restored.meta("mail/api_key").unwrap().unwrap();
    assert_eq!(m.fingerprint, meta.fingerprint);
}

#[test]
fn wrong_passphrase_or_existing_key_restores_nothing() {
    let fx = Fx::new();
    let file = fx.master().export_at(PASS, FAST).unwrap();
    let fresh = tempfile::tempdir().unwrap();
    let e = MasterKey::restore(fresh.path(), &file, "nocturne wrong passphrase").unwrap_err();
    assert!(matches!(e, VaultError::Invalid(_)), "{e}");
    assert!(!fresh.path().join(MASTER_FILE).exists(), "nothing written");
    // A dir that already has a key keeps it: restore never overwrites.
    let other = Fx::new();
    let _ = other.master();
    let before = std::fs::read(other.dir.path().join(MASTER_FILE)).unwrap();
    let e = MasterKey::restore(other.dir.path(), &file, PASS).unwrap_err();
    assert!(matches!(e, VaultError::Io(ref io) if io.kind() == std::io::ErrorKind::AlreadyExists));
    assert_eq!(
        std::fs::read(other.dir.path().join(MASTER_FILE)).unwrap(),
        before
    );
}

#[test]
fn short_passphrase_is_refused_and_fingerprint_is_not_the_key() {
    let fx = Fx::new();
    let k = fx.master();
    let e = k.export_at("short", FAST).unwrap_err();
    assert!(matches!(e, VaultError::Invalid(_)), "{e}");
    let fp = k.fingerprint();
    assert_eq!(fp.len(), 16);
    let raw = std::fs::read(fx.dir.path().join(MASTER_FILE)).unwrap();
    let hex: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    assert!(
        !hex.contains(&fp),
        "fingerprint is derived, not a key prefix"
    );
}
