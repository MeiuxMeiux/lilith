//! REL-15: a data dir at the v0.1.0-beta schema upgrades under HEAD. The old data dir is
//! built in a temp dir from `fixtures/upgrade/beta-schema.sql` (how it is made: README.md
//! there), never from a real database. HEAD's runner gets every plugin migration in the
//! tree plus the kernel ones this crate links (audit, jobs, ledger): applied ones must match
//! by checksum, new ones only add, every beta table, column, index and trigger survives,
//! the audit chain verifies, and the backup taken before the upgrade restores into a NEW
//! file. The rest of the kernel ledger (auth, vault, lilithd) is booted by the binary: the
//! recorded run in docs/public/UPGRADE.md.

#[path = "upgrade_path/rig.rs"]
mod rig;

use lilith_kernel::audit::Verdict;
use lilith_store::migrate;
use rig::{beta, chain, head, ledger, shape};
use rusqlite::Connection;
use std::collections::BTreeSet;

#[test]
fn beta_data_dir_upgrades_additively_and_the_backup_restores_new() {
    let (tmp, db) = beta();
    let (before, beta_ledger, beta_chain) = (shape(&db), ledger(&db), chain(&db));
    assert!(
        matches!(&beta_chain, Verdict::Intact { rows: 3, .. }),
        "{beta_chain:?}"
    );
    assert_eq!(
        beta_ledger.len(),
        74,
        "the dump holds the beta boot's 74 migrations"
    );

    // The operator's pre-upgrade backup: a NEW file beside the live one.
    let backup = tmp.path().join("data/backups/pre-upgrade.sqlite");
    std::fs::create_dir_all(backup.parent().expect("dir")).expect("mkdir");
    let sql = format!("VACUUM INTO '{}'", backup.display());
    Connection::open(&db)
        .expect("open")
        .execute_batch(&sql)
        .expect("backup");

    let all = head();
    let report = migrate::run(&db, &all).expect("HEAD migrations apply over beta");
    let snap = report
        .snapshot
        .expect("the runner snapshots a non-empty db first");
    assert!(snap.exists() && snap != db, "{}", snap.display());
    let want: BTreeSet<_> = all
        .iter()
        .map(|m| (m.plugin().to_string(), m.version()))
        .collect();
    let got: BTreeSet<_> = report.applied.iter().cloned().collect();
    assert_eq!(
        got,
        &want - &beta_ledger,
        "exactly the migrations beta lacked"
    );
    assert!(
        got.contains(&("crew".into(), 2)),
        "a post-beta migration applied: {got:?}"
    );

    let after = shape(&db);
    let lost: Vec<_> = before.difference(&after).collect();
    assert!(lost.is_empty(), "the upgrade removed {lost:?}");
    assert_eq!(
        chain(&db),
        beta_chain,
        "audit chain verifies, same rows and head"
    );

    // Rollback: the backup restores into a NEW file; an existing target is refused.
    let restored = tmp.path().join("data/backups/restored-1.sqlite");
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&restored)
        .expect("new");
    std::io::copy(&mut std::fs::File::open(&backup).expect("backup"), &mut out).expect("copy");
    let again = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&restored);
    assert!(again.is_err(), "restore must never overwrite a file");
    assert_eq!(
        ledger(&restored),
        beta_ledger,
        "the backup is the beta state"
    );
    assert_eq!(chain(&restored), beta_chain);
    assert_eq!(
        ledger(&db).len(),
        want.union(&beta_ledger).count(),
        "live db untouched by restore"
    );
}

#[test]
fn an_edited_applied_migration_is_refused() {
    let (_tmp, db) = beta();
    let c = Connection::open(&db).expect("open");
    c.execute(
        "UPDATE _migrations SET checksum = 'x' WHERE plugin = 'content' AND version = 1",
        [],
    )
    .expect("tamper ledger");
    drop(c);
    let err = migrate::run(&db, &head()).expect_err("drift must refuse");
    assert!(matches!(err, migrate::Error::Checksum { .. }), "{err}");
    assert_eq!(err.exit_code(), migrate::EXIT_GUARD);
}
