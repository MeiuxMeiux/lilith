//! A Nocturne run walks every leg (DD-08): headcount expected vs counted, check-in per leg,
//! check-out only to a listed pickup person with their code (wrong code refused and
//! audited), incidents, replay-safe writes; legs, menu and reminder scale with the block.

#[path = "dayof_fix.rs"]
mod fix;

use fix::*;
use lilith_plugin_runs::checks::Handover;
use lilith_plugin_runs::incidents::IncidentIn;
use lilith_plugin_runs::manifest::Miss;

fn out(dep: &str, leg: &str, pickup: &str, code: &str) -> Handover {
    Handover {
        dependent: dep.into(),
        leg: leg.into(),
        pickup: pickup.into(),
        code: code.into(),
    }
}

#[test]
fn a_run_walks_every_leg() {
    let g = rig();
    let run = run_of(&g, 240);
    let kids = ["ana-kid1", "bob-kid1", "bob-kid2"];
    for k in kids {
        seat(&g, &run, k);
    }
    let legs = g.r.legs(&run).unwrap();
    let ids: Vec<&str> = legs.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["depart", "arrive", "leave", "return"]);
    let (mut n, last) = (0, legs.last().unwrap().id.clone());
    for l in &legs {
        assert_eq!(l.expected, 3);
        for k in kids {
            n += 1;
            assert!(g
                .r
                .check(&run, k, &l.id, "in", "sam", &op(&format!("k{n}")))
                .unwrap());
        }
        n += 1;
        assert!(g
            .r
            .count_leg(&run, &l.id, 3, "hal", &op(&format!("c{n}")))
            .unwrap());
    }
    assert!(g.r.legs(&run).unwrap().iter().all(|l| l.counted == 3));
    // The handover leg: a plain check-out is refused; the code path is required.
    assert!(g
        .r
        .check(&run, "ana-kid1", &last, "out", "sam", &op("x1"))
        .is_err());
    let r =
        g.r.checkout(&run, &out("ana-kid1", &last, "p1", "0000"), "sam", &Desk);
    assert_eq!(r.unwrap(), Err(Miss::Wrong));
    let au = g.audit.lock().unwrap().clone();
    assert_eq!(au.last().unwrap().1, "runs.checkout.refused");
    assert!(
        !au.last().unwrap().2.contains("0000"),
        "the code is never stored"
    );
    let r =
        g.r.checkout(&run, &out("ana-kid1", &last, "p2", "4321"), "sam", &Desk);
    assert_eq!(
        r.unwrap(),
        Err(Miss::Wrong),
        "code belongs to another pickup person"
    );
    let r =
        g.r.checkout(&run, &out("ana-kid1", &last, "p1", "spam"), "sam", &Desk);
    assert_eq!(r.unwrap(), Err(Miss::Limited));
    let r =
        g.r.checkout(&run, &out("ana-kid1", &last, "p1", "4321"), "sam", &Desk);
    assert_eq!(r.unwrap(), Ok(()));
    assert_eq!(g.audit.lock().unwrap().last().unwrap().1, "runs.checkout");
    // A dependent without a seat on this run cannot be checked.
    assert!(g
        .r
        .check(&run, "zed-kid1", "depart", "in", "sam", &op("z"))
        .is_err());
}

#[test]
fn replayed_writes_apply_once() {
    let g = rig();
    let run = run_of(&g, 240);
    seat(&g, &run, "ana-kid1");
    assert!(g.r.count_leg(&run, "depart", 1, "hal", &op("a")).unwrap());
    assert!(
        !g.r.count_leg(&run, "depart", 9, "hal", &op("a")).unwrap(),
        "replay"
    );
    assert_eq!(g.r.legs(&run).unwrap()[0].counted, 1);
    let i = IncidentIn {
        kind: "injury".into(),
        note: "Scraped knee, cleaned and covered".into(),
        dependent: Some("ana-kid1".into()),
        leg: Some("arrive".into()),
        at: NOW,
    };
    assert!(g
        .r
        .log_incident(&run, "sam", &i, &op("i1"))
        .unwrap()
        .is_some());
    assert!(g
        .r
        .log_incident(&run, "sam", &i, &op("i1"))
        .unwrap()
        .is_none());
    assert_eq!(g.r.incidents(&run).unwrap().len(), 1);
    assert_eq!(g.audit.lock().unwrap().last().unwrap().1, "runs.incident");
    let bad = IncidentIn {
        kind: "weird".into(),
        ..i
    };
    assert!(g.r.log_incident(&run, "sam", &bad, &op("i2")).is_err());
    assert!(g
        .r
        .count_leg(&run, "depart", 1, "hal", &op("bad key!"))
        .is_err());
}

#[test]
fn legs_menu_and_reminder_scale_with_the_block() {
    for block in [180_i64, 300] {
        let g = rig();
        let run = run_of(&g, block as u32);
        let r = g.r.run(&run).unwrap();
        let span = block * 60_000;
        assert_eq!(r.ends_ms - r.starts_ms, span);
        let legs = g.r.legs(&run).unwrap();
        assert_eq!(legs[0].at, r.starts_ms);
        assert_eq!(legs.last().unwrap().at, r.ends_ms);
        assert_eq!(legs[2].at, r.starts_ms + span * 92 / 100);
        let m = g.r.menu(&run).unwrap();
        assert_eq!(m.items[0].1, r.starts_ms + span * 40 / 100);
        assert_eq!(m.reminder, r.starts_ms + span * 85 / 100);
    }
}
