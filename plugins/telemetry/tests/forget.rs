//! Deletion request and salt rotation: forget removes only the named install's rows;
//! salts are blanked by UPDATE after 8 days and nothing else is deleted.

use crate::common;

use common::{batch, ev, rows, telemetry, NOCTURNE_A, NOCTURNE_B};
use serde_json::json;

fn theme() -> Vec<lilith_plugin_telemetry::Incoming> {
    vec![ev("settings.theme", json!({ "theme": "dark" }))]
}

#[test]
fn forget_removes_only_the_named_install() {
    let (t, s, _) = telemetry("forget_scoped");
    t.ingest(&batch(NOCTURNE_A, theme())).unwrap();
    t.ingest(&batch(NOCTURNE_B, theme())).unwrap();
    let before = rows(&s);
    assert_eq!(before.len(), 2);
    assert_eq!(t.forget(NOCTURNE_A).unwrap(), 1);
    let after = rows(&s);
    assert_eq!(after.len(), 1, "the second install's rows survive");
    let b_hash = lilith_plugin_telemetry::salt::hash(&live_salt(&s), NOCTURNE_B);
    assert_eq!(after[0].0, b_hash);
    assert_eq!(t.forget(NOCTURNE_A).unwrap(), 0, "forget is idempotent");
}

#[test]
fn forget_reaches_every_live_week() {
    let (t, s, clock) = telemetry("forget_weeks");
    t.ingest(&batch(NOCTURNE_A, theme())).unwrap();
    clock.days(7);
    t.ingest(&batch(NOCTURNE_A, theme())).unwrap();
    t.ingest(&batch(NOCTURNE_B, theme())).unwrap();
    let all = rows(&s);
    assert_eq!(all.len(), 3);
    assert_eq!(t.forget(NOCTURNE_A).unwrap(), 2);
    assert_eq!(rows(&s).len(), 1);
}

#[test]
fn salts_rotate_weekly_and_blank_after_eight_days() {
    let (t, s, clock) = telemetry("forget_rotate");
    t.ingest(&batch(NOCTURNE_A, theme())).unwrap();
    clock.days(7);
    t.ingest(&batch(NOCTURNE_A, theme())).unwrap();
    let hashes: Vec<_> = rows(&s).into_iter().map(|r| r.0).collect();
    assert_ne!(hashes[0], hashes[1], "the hash rotates with the week");
    clock.days(8);
    t.rotate().unwrap();
    let salts: Vec<(i64, Option<Vec<u8>>)> = s
        .read(|c| c.all("SELECT week, salt FROM telemetry_salts ORDER BY week", []))
        .unwrap();
    assert_eq!(salts.len(), 2, "salt rows are blanked, never deleted");
    assert!(salts.iter().all(|(_, salt)| salt.is_none()));
    assert_eq!(
        t.forget(NOCTURNE_A).unwrap(),
        0,
        "blanked weeks are unlinkable"
    );
    assert_eq!(rows(&s).len(), 2, "aggregates outlive their salt");
}

fn live_salt(s: &lilith_store::Store) -> Vec<u8> {
    s.read(|c| {
        c.one::<(Vec<u8>,)>(
            "SELECT salt FROM telemetry_salts WHERE salt IS NOT NULL",
            [],
        )
    })
    .unwrap()
    .0
}
