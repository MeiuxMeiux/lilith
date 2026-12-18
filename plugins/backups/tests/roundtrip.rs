//! Decrypt round-trip: the sealed object opens with the in-test identity into a
//! database that passes integrity_check and has the same row counts. Restore proper
//! (a new file, never in place) is O5-09.

use crate::common;

use common::{bucket, Fixture};
use lilith_plugin_backups::{open, Config, Error};
use lilith_storage::{ObjectKey, ObjectStore};
use rusqlite::Connection;

#[test]
fn decrypt_round_trip_matches_row_counts() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    fx.insert(321);
    let objects = bucket(dir.path());
    let run = fx.runner(objects.clone()).run("drill").unwrap();

    let sealed = objects
        .get(&ObjectKey::parse(&run.object_key).unwrap())
        .unwrap();
    let plain = open(&sealed, &fx.identity).unwrap();
    let restored = dir.path().join("restored");
    std::fs::write(&restored, plain).unwrap();

    let c = Connection::open(&restored).unwrap();
    let check: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(check, "ok");
    let n: i64 = c
        .query_row("SELECT COUNT(*) FROM demo_rows", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, fx.count("SELECT COUNT(*) FROM demo_rows"));
    assert_eq!(n, 321);
}

#[test]
fn wrong_identity_cannot_open() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    let objects = bucket(dir.path());
    let run = fx.runner(objects.clone()).run("drill").unwrap();
    let sealed = objects
        .get(&ObjectKey::parse(&run.object_key).unwrap())
        .unwrap();
    let other = common::x25519();
    assert!(matches!(open(&sealed, &other), Err(Error::Decrypt(_))));
}

#[test]
fn config_refuses_a_secret_key() {
    let secret = common::x25519();
    let text = age::secrecy::ExposeSecret::expose_secret(&secret.to_string()).to_string();
    assert!(matches!(
        Config::new("unused", &text),
        Err(Error::Config(_))
    ));
    assert!(matches!(
        Config::new("unused", "not-a-key"),
        Err(Error::Config(_))
    ));
}
