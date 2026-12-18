//! Assignment: a cert ending inside the run day blocks; unassign drops capacity and flags
//! overbooked seats without cancelling; renewals unblock; readiness names short runs.

use crate::common;

use lilith_plugin_crew::Error;

#[test]
fn cert_ending_on_or_before_the_run_day_blocks() {
    let g = common::rig();
    g.run("sun", "2026-12-13", Some(24), 0);
    let lapsing = g.adult("Ada", "2026-12-13");
    match g.r.assign("sun", &lapsing, "lead") {
        Err(Error::NotAssignable(why)) => assert!(why.contains("2026-12-13"), "{why}"),
        other => panic!("expected not assignable, got {other:?}"),
    }
    let fine = g.adult("Bo", "2026-12-14");
    assert_eq!(g.r.assign("sun", &fine, "lead").unwrap().len(), 1);
}

#[test]
fn adult_without_required_cert_is_not_assignable_and_renewal_unblocks() {
    let g = common::rig();
    g.run("sun", "2026-12-13", None, 0);
    let m = g.r.add_member("Cy", "adult", "", None).unwrap();
    assert!(matches!(
        g.r.assign("sun", &m.id, "crew"),
        Err(Error::NotAssignable(_))
    ));
    g.r.add_cert(&m.id, "background", "2026-12-01").unwrap();
    assert!(matches!(
        g.r.assign("sun", &m.id, "crew"),
        Err(Error::NotAssignable(_))
    ));
    let again = g.r.add_cert(&m.id, "background", "2027-12-01").unwrap();
    let v = g.r.view().unwrap();
    assert_eq!(
        v.members[0].certs,
        vec![again],
        "renewal replaces, one cert per kind"
    );
    assert!(g.r.assign("sun", &m.id, "crew").is_ok());
}

#[test]
fn juniors_need_no_required_kind_but_bad_input_is_refused() {
    let g = common::rig();
    g.run("sun", "2026-12-13", None, 0);
    let j = g.r.add_member("Di", "junior", "", None).unwrap();
    assert!(g.r.assign("sun", &j.id, "crew").is_ok());
    assert!(matches!(
        g.r.assign("sun", &j.id, "boss"),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        g.r.add_member("Ed", "elder", "", None),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        g.r.add_cert(&j.id, "tattoo", "2027-01-01"),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        g.r.add_cert(&j.id, "background", "soon"),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        g.r.assign("nope", &j.id, "crew"),
        Err(Error::Unknown)
    ));
}

#[test]
fn unassign_drops_capacity_and_flags_overbooked_never_cancels() {
    let g = common::rig();
    g.run("sun", "2026-12-13", Some(40), 20);
    let ids: Vec<String> = ["Ada", "Bo", "Cy"]
        .iter()
        .map(|n| g.adult(n, "2027-06-01"))
        .collect();
    for id in &ids {
        g.r.assign("sun", id, "crew").unwrap();
    }
    assert_eq!(g.r.cap("sun"), Some(24));
    let left = g.r.unassign("sun", &ids[2]).unwrap();
    assert_eq!((left.cap, left.overbooked, left.crew.len()), (16, 4, 2));
    let left = g.r.unassign("sun", &ids[1]).unwrap();
    assert_eq!(
        (left.cap, left.overbooked),
        (0, 20),
        "under the minimum: nobody"
    );
    assert!(matches!(g.r.unassign("sun", &ids[1]), Err(Error::Unknown)));
}

#[test]
fn a_cert_lapsing_after_assignment_stops_counting() {
    let g = common::rig();
    g.run("sun", "2026-12-13", None, 0);
    let a = g.adult("Ada", "2027-06-01");
    let b = g.adult("Bo", "2027-06-01");
    g.r.assign("sun", &a, "lead").unwrap();
    g.r.assign("sun", &b, "crew").unwrap();
    assert_eq!(g.r.cap("sun"), Some(16));
    assert!(g.r.ready().is_ok());
    g.r.add_cert(&b, "first_aid", "2026-12-10").unwrap();
    assert_eq!(g.r.cap("sun"), Some(0));
    let red = g.r.ready().unwrap_err();
    assert!(
        red.contains("Nocturne sun") && red.contains("1 of 2"),
        "{red}"
    );
}

#[test]
fn readiness_ignores_closed_and_past_runs() {
    let g = common::rig();
    g.run("old", "2026-12-01", None, 0);
    g.run("shut", "2026-12-20", None, 0);
    g.runs.0.lock().unwrap().get_mut("shut").unwrap().open = false;
    assert!(g.r.ready().is_ok());
    g.run("sun", "2026-12-13", None, 0);
    assert!(g.r.ready().is_err());
    let v = g.r.runs_view().unwrap();
    assert_eq!(
        v.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["sun", "shut"]
    );
    assert_eq!(lilith_plugin_crew::day_of(common::NOW), "2026-12-08");
}
