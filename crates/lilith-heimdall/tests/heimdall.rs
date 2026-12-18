//! W8-02 acceptance on a fake clock: no good backup in N hours raises the alarm,
//! an unknown beater is reported, renewals remind by default.

use lilith_heimdall::beat::{assess, Beat, Expected};
use lilith_heimdall::renew::{due, Kind, Renewal};
use lilith_heimdall::{backup_alarm, Finding};

const H: u64 = 3_600_000;
const T0: u64 = 1_790_000_000_000;

#[test]
fn no_good_backup_in_n_hours_raises_the_alarm() {
    assert_eq!(backup_alarm(Some(29 * H), 30), None);
    assert_eq!(backup_alarm(Some(30 * H), 30), None);
    let late = backup_alarm(Some(31 * H), 30).unwrap();
    assert_eq!(late.line(), "last good backup 31 h ago (limit 30 h)");
    assert_eq!(
        backup_alarm(None, 6),
        Some(Finding::NoGoodBackup {
            age_ms: None,
            max_hours: 6
        })
    );
    assert!(backup_alarm(Some(31 * H), 0).is_some(), "0 = default 30 h");
}

#[test]
fn unknown_stale_never_and_failing_beaters_are_reported() {
    let roster = vec![
        Expected {
            host: "nocturne-web".into(),
            every_ms: 0,
        },
        Expected {
            host: "nocturne-cache".into(),
            every_ms: 2 * H,
        },
        Expected {
            host: "nocturne-worker".into(),
            every_ms: 0,
        },
    ];
    let beats = vec![
        Beat::new("NOCTURNE-WEB", T0 - 3 * H, vec![("disk".into(), true)]).unwrap(),
        Beat::new("nocturne-web", T0 - H, vec![("backup".into(), false)]).unwrap(),
        Beat::new("nocturne-cache", T0 - 3 * H, vec![]).unwrap(),
        Beat::new("stranger.example", T0 - H, vec![]).unwrap(),
    ];
    let lines: Vec<String> = assess(&roster, &beats, T0)
        .iter()
        .map(Finding::line)
        .collect();
    assert_eq!(
        lines,
        [
            "nocturne-cache: no heartbeat for 3 h",
            "nocturne-web: check backup failing",
            "nocturne-worker: listed but never sent a heartbeat",
            "stranger.example: heartbeat from a host not on the roster",
        ]
    );
    assert!(Beat::new("bad host", T0, vec![]).is_none());
    assert!(Beat::new(&"x".repeat(65), T0, vec![]).is_none());
}

#[test]
fn renewals_remind_by_default_and_off_needs_a_reason() {
    let day = 86_400_000_i64;
    let now = T0 as i64;
    let items = vec![
        Renewal::new("box: nocturne-web", Kind::Box, now + 20 * day),
        Renewal::new("example.com", Kind::Domain, now + 3 * day),
        Renewal::new("far.example", Kind::Domain, now + 90 * day),
        Renewal::new("nocturne-spare", Kind::Box, now + 2 * day)
            .without_reminder("being cancelled"),
        Renewal::new("kept.example", Kind::Domain, now + day).without_reminder("  "),
    ];
    assert!(items[0].reminds() && !items[3].reminds() && items[4].reminds());
    let lines: Vec<String> = due(&items, now).iter().map(Finding::line).collect();
    assert_eq!(
        lines,
        [
            "kept.example: renewal due in 1 day(s)",
            "example.com: renewal due in 3 day(s)",
            "box: nocturne-web: renewal due in 20 day(s)",
        ]
    );
}
