//! The R2 contract suite, run on GCS (XML API, HMAC interop key) against replayed,
//! hand-written, response-only fixtures. The HMAC secret is a fake runtime value in a
//! temp-dir vault; no network, no real account.

use std::path::PathBuf;
use std::sync::Arc;

use lilith_egress::{Egress, Ledger, LedgerRefusal, Registry, Reservation, ZeroCap};
use lilith_store::Store;
use lilith_vault::{MasterKey, Vault};

use super::{GcsConfig, GcsStore};
use crate::r2::{VaultCredentials, MIN_PART};
use crate::{ObjectKey, ObjectStore, PutOutcome, StorageError};

const SECRET: &[u8] = b"nocturne-gcs-hmac-secret-not-real";
pub(super) const ACCESS_ID: &str = "GOOG1ENOCTURNETESTACCESSID";

/// Test ledger that grants every reservation (replay never reaches the network).
#[derive(Debug)]
struct Allow;

impl Ledger for Allow {
    fn reserve(&self, capability: &str, cents: u64) -> Result<Reservation, LedgerRefusal> {
        let id = capability.to_string();
        Ok(Reservation { id, cents })
    }
    fn settle(&self, _r: Reservation, _sent: bool) {}
}

pub(super) struct Fx {
    _dir: tempfile::TempDir,
    pub store: GcsStore,
}

pub(super) fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gcs")
}

pub(super) fn fx_with(ledger: Arc<dyn Ledger>) -> Fx {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.sqlite");
    lilith_vault::install(&db).unwrap();
    let master = MasterKey::load_or_create(dir.path()).unwrap().0;
    let vault = Vault::open(Store::open(&db).unwrap(), master).unwrap();
    vault.put("storage/gcs/nocturne-media", SECRET).unwrap();
    let h = vault.handle("storage/gcs/nocturne-media").unwrap();
    let creds = VaultCredentials::new(Arc::new(vault), h, ACCESS_ID).unwrap();
    let mut cfg = GcsConfig::new("nocturne-media");
    (cfg.part_size, cfg.multipart_threshold) = (MIN_PART, MIN_PART);
    let reg = cfg
        .capabilities(1024 * 1024)
        .into_iter()
        .fold(Registry::new(), Registry::with);
    let egress = Arc::new(Egress::replay(reg, ledger, fixtures()));
    let store = GcsStore::new(cfg, egress, Arc::new(creds))
        .unwrap()
        .with_clock(|| 1_795_057_445);
    Fx { _dir: dir, store }
}

pub(super) fn fx() -> Fx {
    fx_with(Arc::new(Allow))
}

pub(super) fn k(s: &str) -> ObjectKey {
    ObjectKey::parse(s).unwrap()
}

#[test]
fn put_get_head_delete_replay() {
    let f = fx();
    let s = &f.store;
    s.put(&k("img/hello.txt"), b"hello nocturne").unwrap();
    assert_eq!(s.get(&k("img/hello.txt")).unwrap(), b"hello nocturne");
    assert_eq!(s.head(&k("img/hello.txt")).unwrap().unwrap().size, 14);
    assert!(s.head(&k("img/missing.txt")).unwrap().is_none());
    assert!(s.delete(&k("img/hello.txt")).unwrap());
    assert!(!s.delete(&k("img/missing.txt")).unwrap());
    let o = s.ops();
    assert_eq!((o.puts, o.gets, o.heads, o.deletes), (1, 1, 4, 1));
    assert_eq!((o.class_a, o.class_b), (2, 5));
}

#[test]
fn put_content_heads_first() {
    let f = fx();
    let (_, out) = f.store.put_content("img", b"hello nocturne").unwrap();
    assert_eq!(out, PutOutcome::AlreadyPresent);
    let o = f.store.ops();
    assert_eq!(
        (o.heads, o.puts, o.class_a),
        (1, 0, 0),
        "repeat costs one class B"
    );
    let (_, out) = f.store.put_content("img", b"new nocturne").unwrap();
    assert_eq!(out, PutOutcome::Written);
    let o = f.store.ops();
    assert_eq!((o.heads, o.puts, o.class_a), (2, 1, 1));
}

#[test]
fn wrong_credentials_give_a_gcs_fix() {
    let f = fx();
    for (key, code, hint) in [
        ("img/denied.txt", "SignatureDoesNotMatch", "HMAC secret"),
        (
            "img/unknown-id.txt",
            "InvalidAccessKeyId",
            "Interoperability",
        ),
        ("img/inactive.txt", "InvalidSecurity", "Interoperability"),
    ] {
        match f.store.get(&k(key)) {
            Err(e @ StorageError::Credentials { .. }) => {
                let msg = e.to_string();
                let ok = msg.contains(code) && msg.contains(hint) && msg.contains("(Keys)");
                assert!(ok, "{msg}");
            }
            other => panic!("{key}: {other:?}"),
        }
    }
}

#[test]
fn zero_cap_refuses_paid_calls() {
    let f = fx_with(Arc::new(ZeroCap));
    match f.store.get(&k("img/hello.txt")) {
        Err(StorageError::Refused(m)) => assert!(m.contains("$0"), "{m}"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        f.store.put(&k("img/hello.txt"), b"x"),
        Err(StorageError::Refused(_))
    ));
}

#[test]
fn blocking_api_refuses_inside_a_runtime() {
    let f = fx();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let r = rt.block_on(async { f.store.head(&k("img/hello.txt")) });
    assert!(matches!(r, Err(StorageError::Blocking)));
}
