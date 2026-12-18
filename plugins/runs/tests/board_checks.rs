//! Board checks: `confirmed` only when every active required check is green (then the host
//! requirements); checks are admin-defined; overrides need a logged reason.

mod common;

use common::*;
use lilith_plugin_runs::reqcheck::Check;
use lilith_plugin_runs::tx::Ask;
use lilith_plugin_runs::Error;

const SEEDS: [&str; 5] = [
    "waiver",
    "venue_member",
    "venue_waiver",
    "emergency",
    "pickup",
];

fn seat(g: &Rig, run: &str, dep: &str) -> String {
    let a = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    g.r.hold(run, "ana", &a).unwrap().id
}

#[test]
fn confirmed_only_when_required_checks_are_green() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run, "ana-kid1");
    g.pass("ana-kid1");
    match g.r.confirm_checked(&s, "admin") {
        Err(Error::Gate(no)) => assert_eq!(no, SEEDS.to_vec()),
        other => panic!("{other:?}"),
    }
    assert_eq!(g.r.seat(&s).unwrap().state, "pending_checks");
    assert_eq!(
        g.audit.lock().unwrap().last().unwrap().1,
        "runs.confirm.refused"
    );
    for c in &SEEDS[..4] {
        g.r.set_check(&s, c, true, "", "staff1").unwrap();
    }
    assert!(matches!(g.r.confirm_checked(&s, "admin"), Err(Error::Gate(n)) if n == ["pickup"]));
    g.r.set_check(&s, "pickup", true, "grandma on list", "staff2")
        .unwrap();
    assert_eq!(g.r.confirm_checked(&s, "admin").unwrap().state, "confirmed");
}

#[test]
fn checks_are_admin_defined() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run, "bo-kid1");
    g.pass("bo-kid1");
    for c in SEEDS {
        g.r.put_check(
            &Check {
                id: c.into(),
                label: c.into(),
                required: false,
                active: true,
                sort: 0,
            },
            "admin",
        )
        .unwrap();
    }
    let extra = Check {
        id: "allergy_plan".into(),
        label: "Allergy plan on file".into(),
        required: true,
        active: true,
        sort: 60,
    };
    g.r.put_check(&extra, "admin").unwrap();
    assert!(g.r.checks().unwrap().contains(&extra));
    assert!(matches!(
        g.r.put_check(
            &Check {
                id: "Bad Id".into(),
                ..extra.clone()
            },
            "admin"
        ),
        Err(Error::Invalid(_))
    ));
    assert!(
        matches!(g.r.confirm_checked(&s, "admin"), Err(Error::Gate(n)) if n == ["allergy_plan"])
    );
    g.r.put_check(
        &Check {
            active: false,
            ..extra
        },
        "admin",
    )
    .unwrap();
    assert_eq!(
        g.r.confirm_checked(&s, "admin").unwrap().state,
        "confirmed",
        "inactive never gates"
    );
    assert!(matches!(
        g.r.set_check(&s, "nope", true, "", "admin"),
        Err(Error::Unknown)
    ));
}

#[test]
fn every_check_change_is_logged_with_who_and_when() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run, "di-kid1");
    g.r.set_check(&s, "emergency", true, "called mom", "staff1")
        .unwrap();
    g.set(NOW + HOUR);
    g.r.set_check(&s, "emergency", false, "number dead", "staff2")
        .unwrap();
    let ev = g.r.seat_events(&s).unwrap();
    let checks: Vec<_> = ev.iter().filter(|e| e.0 == "check").collect();
    assert_eq!(checks.len(), 2);
    assert!(
        checks[1].3.starts_with("staff2|emergency=no number dead"),
        "{:?}",
        checks[1]
    );
    let line = &g.r.board_rows(&run, &Default::default()).unwrap()[0];
    let c = line.checks.iter().find(|c| c.check == "emergency").unwrap();
    assert_eq!(
        (c.ok, c.by.as_deref(), c.at_ms),
        (false, Some("staff2"), Some(NOW + HOUR))
    );
    assert_eq!(g.audit.lock().unwrap().last().unwrap().1, "runs.check");
}
