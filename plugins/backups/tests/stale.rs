//! W8-02 Noah alarm on a test clock: the newest good run's age feeds Heimdall's
//! "no good backup in N hours"; failed and running attempts never count.

use crate::common;

use common::Fixture;
use lilith_heimdall::{backup_alarm, Finding};
use lilith_plugin_backups::last_good_age_ms;
use lilith_store::params;

const H: u64 = 3_600_000;
const T0: u64 = 1_790_000_000_000;

fn run(fx: &Fixture, id: &str, at: u64, status: &str) {
    let at = i64::try_from(at).unwrap();
    fx.store
        .write(|c| {
            c.execute(
                "INSERT INTO backups_runs (id, started_at, finished_at, status)
                 VALUES (?1, ?2, ?2, ?3)",
                params![id, at, status],
            )
        })
        .unwrap();
}

#[test]
fn no_good_backup_in_n_hours_raises_the_alarm() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    assert_eq!(last_good_age_ms(&fx.store, T0).unwrap(), None);
    assert!(matches!(
        backup_alarm(None, 30),
        Some(Finding::NoGoodBackup { age_ms: None, .. })
    ));
    run(&fx, "r1", T0 - 40 * H, "ok");
    run(&fx, "r2", T0 - 10 * H, "failed");
    run(&fx, "r3", T0 - H, "running");
    let age = last_good_age_ms(&fx.store, T0).unwrap();
    assert_eq!(age, Some(40 * H));
    assert!(backup_alarm(age, 30).is_some(), "40 h > 30 h: alarm");
    run(&fx, "r4", T0 - 2 * H, "ok");
    let age = last_good_age_ms(&fx.store, T0).unwrap();
    assert_eq!(age, Some(2 * H));
    assert_eq!(backup_alarm(age, 30), None);
    // the clock moves on with no new good run: the alarm comes back
    let later = last_good_age_ms(&fx.store, T0 + 29 * H).unwrap();
    assert_eq!(
        backup_alarm(later, 30).unwrap().line(),
        "last good backup 31 h ago (limit 30 h)"
    );
}
