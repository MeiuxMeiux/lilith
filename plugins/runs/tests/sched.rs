//! Templates: any weekdays, start, block length (3/4/5 h), range, skip dates; closed by
//! default; idempotent. Move one run and bulk-edit with preview and one notice per parent.

mod common;

use common::*;
use lilith_plugin_runs::moves::Move;
use lilith_plugin_runs::tx::Ask;

/// 2026-12-13 00:00 UTC.
const SUN: i64 = NOW - 12 * HOUR + 5 * DAY;

#[test]
fn block_lengths_three_four_five_hours() {
    let g = rig();
    for h in [3u32, 4, 5] {
        let mut t = sunday(h * 60);
        t.start_min = 16 * 60;
        t.name = format!("Nocturne {h}h");
        let id = g.r.add_template(&t).unwrap();
        let run = g.r.run(&g.r.generate(&id).unwrap()[0]).unwrap();
        assert_eq!(run.ends_ms - run.starts_ms, i64::from(h) * HOUR);
        assert_eq!(run.starts_ms, SUN + 21 * HOUR, "16:00 EST = 21:00 UTC");
    }
    let mut t = sunday(240);
    t.block_min = None;
    let id = g.r.add_template(&t).unwrap();
    let run = g.r.run(&g.r.generate(&id).unwrap()[0]).unwrap();
    assert_eq!(run.ends_ms - run.starts_ms, 4 * HOUR, "default block");
    assert!(g.r.add_template(&sunday(10)).is_err());
}

#[test]
fn weekdays_range_skips_closed_and_idempotent() {
    let g = rig();
    let mut t = sunday(240);
    t.weekdays = vec![0, 6];
    t.from_day = "2026-12-12".into();
    t.to_day = "2026-12-27".into();
    t.skip = vec!["2026-12-20".into()];
    let id = g.r.add_template(&t).unwrap();
    let ids = g.r.generate(&id).unwrap();
    let days: Vec<String> = ids.iter().map(|i| g.r.run(i).unwrap().day).collect();
    assert_eq!(
        days,
        [
            "2026-12-12",
            "2026-12-13",
            "2026-12-19",
            "2026-12-26",
            "2026-12-27"
        ]
    );
    assert!(
        ids.iter().all(|i| !g.r.run(i).unwrap().open),
        "closed by default"
    );
    assert!(g.r.generate(&id).unwrap().is_empty(), "idempotent");
    assert!(g.r.public_runs().unwrap().is_empty());
    g.r.set_template_active(&id, false).unwrap();
    assert!(g.r.generate(&id).is_err(), "off template generates nothing");
}

#[test]
fn move_preview_then_apply_notifies_each_parent_once() {
    let g = rig();
    let run = g.open_run();
    for (gd, k) in [("ana", "ana-kid1"), ("ana", "ana-kid2"), ("bo", "bo-kid1")] {
        g.r.hold(
            &run,
            gd,
            &Ask {
                dependent: k.into(),
                ..Ask::default()
            },
        )
        .unwrap();
    }
    let before = g.r.run(&run).unwrap();
    let m = Move {
        day: Some("2026-12-20".into()),
        start_min: Some(13 * 60),
        block_min: Some(180),
    };
    let p = g.r.move_run(&run, &m, false).unwrap();
    assert_eq!((p.seats, p.guardians.len()), (3, 2));
    assert_eq!(g.r.run(&run).unwrap(), before, "preview writes nothing");
    assert!(g.r.notices(&run).unwrap().is_empty());
    g.r.move_run(&run, &m, true).unwrap();
    let after = g.r.run(&run).unwrap();
    assert_eq!(
        (after.day.as_str(), after.ends_ms - after.starts_ms),
        ("2026-12-20", 3 * HOUR)
    );
    let n = g.r.notices(&run).unwrap();
    assert_eq!(
        n.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        ["ana", "bo"]
    );
}

#[test]
fn bulk_edit_future_runs_of_a_template() {
    let g = rig();
    let mut t = sunday(240);
    t.to_day = "2026-12-27".into();
    let id = g.r.add_template(&t).unwrap();
    let ids = g.r.generate(&id).unwrap();
    let from = g.r.run(&ids[1]).unwrap().starts_ms;
    let m = Move {
        start_min: Some(16 * 60),
        block_min: Some(300),
        ..Move::default()
    };
    let rep = g.r.bulk_edit(&id, from, &m, true).unwrap();
    assert_eq!(rep.runs.len(), 2);
    assert_eq!(
        g.r.run(&ids[0]).unwrap().starts_ms,
        SUN + 16 * HOUR,
        "before from: untouched"
    );
    assert_eq!(
        g.r.run(&ids[1]).unwrap().starts_ms,
        SUN + 7 * DAY + 21 * HOUR
    );
    let r2 = g.r.run(&ids[2]).unwrap();
    assert_eq!(r2.ends_ms - r2.starts_ms, 5 * HOUR);
}
