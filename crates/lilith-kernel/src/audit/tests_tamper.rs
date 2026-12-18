//! Tampering through a raw connection (tests only): someone with the database file can
//! switch triggers off, but `verify` still names the first bad row.

use rusqlite::{config::DbConfig, Connection};

use super::tests::{add, ev, fresh};
use super::{row_hash, verify, Row, Verdict};

/// A raw connection with triggers disabled, as an attacker with file access would use.
fn raw(path: &std::path::Path) -> Connection {
    let c = Connection::open(path).unwrap();
    c.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false)
        .unwrap();
    c
}

fn broken_at(v: Verdict) -> i64 {
    match v {
        Verdict::Broken { seq, .. } => seq,
        Verdict::Intact { .. } => panic!("tampering went unnoticed"),
    }
}

#[test]
fn edited_data_fails_at_that_row() {
    let (_d, path, s) = fresh();
    for i in 0..10 {
        add(&s, &ev(i));
    }
    let n = raw(&path)
        .execute(
            r#"UPDATE audit_log SET data = '{"post":"forged"}' WHERE seq = 5"#,
            [],
        )
        .unwrap();
    assert_eq!(n, 1);
    assert_eq!(broken_at(verify(&s).unwrap()), 5);
}

#[test]
fn rehashed_row_fails_at_the_next_row() {
    let (_d, path, s) = fresh();
    let rows: Vec<Row> = (0..6).map(|i| add(&s, &ev(i))).collect();
    let mut forged = rows[2].clone();
    forged.actor = "admin:mallory".into();
    forged.hash = row_hash(&forged);
    raw(&path)
        .execute(
            "UPDATE audit_log SET actor = ?1, hash = ?2 WHERE seq = 3",
            [&forged.actor, &forged.hash],
        )
        .unwrap();
    assert_eq!(broken_at(verify(&s).unwrap()), 4);
}

#[test]
fn removed_row_fails_at_its_seq() {
    let (_d, path, s) = fresh();
    for i in 0..5 {
        add(&s, &ev(i));
    }
    raw(&path)
        .execute("DELETE FROM audit_log WHERE seq = 3", [])
        .unwrap();
    assert_eq!(broken_at(verify(&s).unwrap()), 3);
}

#[test]
fn edited_timestamp_fails_at_that_row() {
    let (_d, path, s) = fresh();
    for i in 0..4 {
        add(&s, &ev(i));
    }
    raw(&path)
        .execute("UPDATE audit_log SET ts = ts + 1 WHERE seq = 2", [])
        .unwrap();
    assert_eq!(broken_at(verify(&s).unwrap()), 2);
}
