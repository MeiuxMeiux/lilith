//! HEARTH-09c, throwaway test key, TempDir: a signed bundle is verified, staged, installed
//! as a NEW release folder, the db snapshotted and migrated; Roll back restores (newer kept).

use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use lilith_update::{Asset, Manifest, SIG_PREFIX};
use rusqlite::Connection;
use sha2::{Digest, Sha256};

use super::rollback::{applied, rollback, snapshot};
use super::versions::{self, exe, install, switch, State};
use crate::hermes::Hermes;

const NOW: i64 = 1_800_000_000;

fn part(name: &str, bytes: &[u8]) -> Asset {
    Asset {
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        url: format!("https://dl.nocturne.example/v1.3.0/{name}"),
        sha256: format!("{:x}", Sha256::digest(bytes)),
        size: bytes.len() as u64,
        part: name.into(),
    }
}

fn signed(parts: Vec<Asset>) -> (Vec<u8>, Vec<u8>, SigningKey) {
    let key = SigningKey::from_bytes(&[9; 32]);
    let m = Manifest {
        channel: "stable".into(),
        version: "v1.3.0".into(),
        released: NOW - 60,
        expires: NOW + 3600,
        min_from: None,
        rollout: 100,
        notes: String::new(),
        assets: parts,
    };
    let raw = serde_json::to_vec(&m).unwrap();
    let mut msg = SIG_PREFIX.as_bytes().to_vec();
    msg.extend_from_slice(&raw);
    let sig = base64::engine::general_purpose::STANDARD.encode(key.sign(&msg).to_bytes());
    (raw, sig.into_bytes(), key)
}

fn sql(db: &std::path::Path, q: &str) {
    Connection::open(db).unwrap().execute_batch(q).unwrap();
}

fn titles(db: &std::path::Path) -> Vec<String> {
    let c = Connection::open(db).unwrap();
    let mut q = c.prepare("SELECT title FROM nocturne_posts").unwrap();
    let r = q.query_map([], |r| r.get(0)).unwrap();
    r.map(Result::unwrap).collect()
}

const V1: &str = "CREATE TABLE _migrations (plugin TEXT, version INTEGER, checksum TEXT);
    INSERT INTO _migrations VALUES ('nocturne', 1, 'a');
    CREATE TABLE nocturne_posts (id INTEGER PRIMARY KEY, title TEXT);
    INSERT INTO nocturne_posts (title) VALUES ('before update');";

fn first(root: &std::path::Path) {
    install(root, "v1.2.0", &[]).unwrap();
    switch(root, "v1.2.0").unwrap();
}

#[test]
fn update_then_roll_back_keeps_data() {
    let t = tempfile::tempdir().unwrap();
    let (root, db) = (t.path(), t.path().join("lilith.sqlite"));
    first(root);
    sql(&db, V1);
    let (tray, daemon) = (b"tray v1.3.0".as_slice(), b"lilithd v1.3.0".as_slice());
    let (raw, sig, key) = signed(vec![part("tray", tray), part("lilithd", daemon)]);
    let h = Hermes::with_keys(vec![key.verifying_key()], "stable", root, "install-1");
    let b = h.decide_bundle(&raw, &sig, "v1.2.0", NOW).unwrap();
    let staged: Vec<_> = [("tray", tray), ("lilithd", daemon)]
        .iter()
        .map(|(n, bytes)| {
            (
                *n,
                h.stage_asset("v1.3.0", b.part(n).unwrap(), bytes).unwrap(),
            )
        })
        .collect();
    assert!(h
        .stage_asset("v1.3.0", b.part("tray").unwrap(), b"forged")
        .is_err());
    let refs: Vec<_> = staged.iter().map(|(n, p)| (*n, p.as_path())).collect();
    install(root, "v1.3.0", &refs).unwrap();
    assert!(
        install(root, "v1.3.0", &refs).is_err(),
        "a release folder is never replaced"
    );
    assert_eq!(
        std::fs::read(exe(root, "v1.3.0", "lilithd")).unwrap(),
        daemon
    );
    let snap = snapshot(root, &db, "v1.3.0").unwrap();
    switch(root, "v1.3.0").unwrap();
    // The newer lilithd migrates and writes.
    sql(
        &db,
        "INSERT INTO _migrations VALUES ('nocturne', 2, 'b');
        ALTER TABLE nocturne_posts ADD COLUMN body TEXT;
        INSERT INTO nocturne_posts (title) VALUES ('after update');",
    );
    let r = rollback(root, &db).unwrap();
    let want = State {
        current: "v1.2.0".into(),
        previous: Some("v1.3.0".into()),
    };
    assert_eq!(
        (versions::read(root).unwrap().unwrap(), &r.state),
        (want.clone(), &want)
    );
    assert_eq!(r.restored.as_deref(), Some(snap.as_path()));
    assert_eq!(titles(&db), ["before update"]);
    assert_eq!(applied(&db).unwrap(), [("nocturne".to_string(), 1)]);
    let kept = r.kept.unwrap();
    assert_eq!(
        titles(&kept),
        ["before update", "after update"],
        "newer data kept"
    );
    assert!(
        snap.is_file() && versions::dir(root, "v1.3.0").is_dir(),
        "nothing deleted"
    );
}

#[test]
fn roll_back_without_migration_keeps_live_data_and_needs_a_previous() {
    let t = tempfile::tempdir().unwrap();
    let (root, db) = (t.path(), t.path().join("lilith.sqlite"));
    first(root);
    assert!(rollback(root, &db).is_err(), "nothing to roll back to");
    sql(&db, V1);
    install(root, "v1.3.0", &[]).unwrap();
    snapshot(root, &db, "v1.3.0").unwrap();
    switch(root, "v1.3.0").unwrap();
    sql(
        &db,
        "INSERT INTO nocturne_posts (title) VALUES ('after update');",
    );
    let r = rollback(root, &db).unwrap();
    assert_eq!((r.restored, r.kept), (None, None));
    assert_eq!(titles(&db), ["before update", "after update"]);
    assert!(install(root, "1.4", &[]).is_err() && switch(root, "v9.9.9").is_err());
}
