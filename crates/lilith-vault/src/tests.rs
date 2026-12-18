//! Vault behaviour on temp-dir databases (never a real data dir). Keys are generated
//! at runtime; no key or secret lives in a fixture.

use std::path::{Path, PathBuf};

use lilith_store::Store;
use zeroize::ZeroizeOnDrop;

use crate::{MasterKey, Vault, VaultError, MASTER_FILE};

// A fake, runtime-only value shaped like an API key (fictional product "Nocturne").
pub(crate) const VALUE: &str = "nocturne-test-value-7c41d09e5ab2f";

pub(crate) struct Fx {
    pub dir: tempfile::TempDir,
    pub db: PathBuf,
}

impl Fx {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("nocturne.sqlite");
        crate::install(&db).unwrap();
        Self { dir, db }
    }
    pub fn master(&self) -> MasterKey {
        MasterKey::load_or_create(self.dir.path()).unwrap().0
    }
    pub fn vault(&self) -> Vault {
        Vault::open(Store::open(&self.db).unwrap(), self.master()).unwrap()
    }
}

/// Every byte the database left on disk (db, WAL, shm, migration snapshots).
fn dump(dir: &Path) -> Vec<u8> {
    let mut all = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.file_name().unwrap() != MASTER_FILE {
            all.extend(std::fs::read(&p).unwrap());
        }
    }
    all
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn db_dump_holds_no_plaintext() {
    let fx = Fx::new();
    let v = fx.vault();
    v.put("nocturne.mail", VALUE.as_bytes()).unwrap();
    v.put("nocturne.mail", b"nocturne-second-value-0f9a3b")
        .unwrap();
    v.rotate().unwrap();
    v.rewrap().unwrap();
    let raw = dump(fx.dir.path());
    assert!(contains(&raw, b"nocturne.mail"), "dump read the db");
    for s in [VALUE, "nocturne-second-value-0f9a3b"] {
        assert!(!contains(&raw, s.as_bytes()), "plaintext in dump");
        assert!(
            !contains(&raw, &s.as_bytes()[..12]),
            "plaintext prefix in dump"
        );
    }
    let master = fx.master();
    assert!(!contains(&raw, master.bytes()), "master key in dump");
}

#[test]
fn put_returns_metadata_only_and_use_secret_opens() {
    let fx = Fx::new();
    let v = fx.vault();
    let m = v.put("nocturne.mail", VALUE.as_bytes()).unwrap();
    assert_eq!(m.last4, "ab2f");
    assert_eq!(m.fingerprint.len(), 16);
    assert_eq!(m.key_version, 1);
    assert!(!format!("{m:?}").contains(VALUE));
    let m2 = v.put("nocturne.mail", b"nocturne-other-value-99").unwrap();
    assert_eq!(m2.id, m.id, "replace keeps the row");
    assert_ne!(m2.fingerprint, m.fingerprint);
    assert_eq!(
        v.put("short", b"abc").unwrap().last4,
        "",
        "short secrets show nothing"
    );
    let h = v.handle("nocturne.mail").unwrap();
    let got = v
        .use_secret(&h, |b| b == b"nocturne-other-value-99")
        .unwrap();
    assert!(got);
    assert_eq!(v.list().unwrap().len(), 2);
    assert!(matches!(v.handle("missing"), Err(VaultError::NotFound)));
    assert!(matches!(
        v.put("bad name", b"x"),
        Err(VaultError::Invalid(_))
    ));
    assert!(matches!(v.put("ok", b""), Err(VaultError::Invalid(_))));
}

#[test]
fn debug_is_redacted_and_buffers_zeroize() {
    let fx = Fx::new();
    let v = fx.vault();
    v.put("nocturne.mail", VALUE.as_bytes()).unwrap();
    let h = v.handle("nocturne.mail").unwrap();
    let d = format!("{h:?}");
    assert!(d.contains("<redacted>") && !d.contains(VALUE), "{d}");
    assert_eq!(format!("{:?}", fx.master()), "MasterKey(<redacted>)");
    assert!(format!("{v:?}").contains("MasterKey(<redacted>)"));
    fn wiped<T: ZeroizeOnDrop>() {}
    wiped::<MasterKey>();
    wiped::<crate::crypto::KeyBytes>();
    wiped::<zeroize::Zeroizing<Vec<u8>>>(); // what crypto::open returns
}

#[test]
fn no_serialize_and_no_public_plaintext_getter() {
    let manifest = include_str!("../Cargo.toml");
    assert!(
        !manifest.contains("serde"),
        "vault must not depend on serde"
    );
    let srcs = [
        include_str!("vault.rs"),
        include_str!("rotate.rs"),
        include_str!("master.rs"),
        include_str!("lib.rs"),
        include_str!("meta.rs"),
    ];
    for src in srcs {
        for line in src.lines().filter(|l| l.trim_start().starts_with("pub fn")) {
            let ret = line.split("->").nth(1).unwrap_or("");
            assert!(!ret.contains("u8"), "public fn returns bytes: {line}");
        }
    }
}
