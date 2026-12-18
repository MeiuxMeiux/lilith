//! DD-08W: lilithd serves the day-of routes under `/p/runs/api/day` over the host roster.
//! A Nocturne run with one confirmed dependent: signed out = 401, unassigned = 403; the
//! crew helper sees names + headcount only and counts a leg (a replay is a no-op), but may
//! not check in; the supervisor also sees allergy flags, contacts and pickup persons.
#![cfg(all(feature = "crew", feature = "household"))]

use crate::rig;

use rig::{parse, Rig, Who};

const DAY: &str = "2031-06-06";

/// One run on [`DAY`], one confirmed Nocturne dependent of `guardian`, a contact and a
/// pickup person; `crew` linked users assigned as (user, role). The run id.
pub(crate) fn fixture(r: &Rig, guardian: &Who, crew: &[(&Who, &str)]) -> String {
    let g = guardian.user.to_string();
    let mut sql = vec![
        "INSERT INTO runs_items (id, day, starts_ms, ends_ms, tz, seats, open, created_ms)
         VALUES ('nr1', '2031-06-06', 1960520400000, 1960531200000, 'America/New_York', 8, 1, 0)"
            .to_string(),
        format!(
            "INSERT INTO household_dependents (id, guardian_user, display_name, birth_year,
         has_allergy, dietary, created, updated) VALUES ('nk1', '{g}', 'Nocturne Kid', 2020, 1,
         'peanut', 0, 0)"
        ),
        format!(
            "INSERT INTO household_contacts (id, guardian_user, name, phone, relation, created)
         VALUES ('nc1', '{g}', 'Nocturne Aunt', '+15550100', 'aunt', 0)"
        ),
        format!(
            "INSERT INTO household_pickups (id, guardian_user, name, relation, code_hash,
         created, updated) VALUES ('np1', '{g}', 'Nocturne Uncle', 'uncle', 'x', 0, 0)"
        ),
        format!(
            "INSERT INTO runs_seats (id, run_id, dependent, guardian, state, list_cents,
         price_cents, total_cents, policy_version, created_ms, updated_ms)
         VALUES ('ns1', 'nr1', 'nk1', '{g}', 'confirmed', 0, 0, 0, 1, 0, 0)"
        ),
    ];
    for (i, (w, role)) in crew.iter().enumerate() {
        sql.push(format!(
            "INSERT INTO crew_members (id, user, name, tier, created_ms)
         VALUES ('m{i}', '{}', 'Nocturne Adult {i}', 'adult', 0)",
            w.user
        ));
        sql.push(format!(
            "INSERT INTO crew_assign (run, member, role, at_ms)
         VALUES ('nr1', 'm{i}', '{role}', 0)"
        ));
    }
    let store = &r.booted.state.store;
    for q in &sql {
        store.write(|c| c.execute(q, ())).unwrap();
    }
    "nr1".into()
}

#[tokio::test]
async fn day_routes_filter_by_crew_role() {
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    for id in ["runs", "crew", "household"] {
        p.enable(id).unwrap();
    }
    let owner = r.owner();
    let (helper, sup, outsider) = (r.editor(&owner), r.editor(&owner), r.editor(&owner));
    let run = fixture(&r, &owner, &[(&helper, "helper"), (&sup, "supervisor")]);
    let man = format!("/p/runs/api/day/runs/{run}/manifest");

    let (code, _, t) = r.call("GET", &man, None, false, None).await;
    assert_eq!(code, 401, "signed out: {t}");
    let (code, _, t) = r.call("GET", &man, Some(&outsider), false, None).await;
    assert_eq!(
        (code, parse(&t)["error"].as_str()),
        (403, Some("not_assigned")),
        "{t}"
    );

    let list = format!("/p/runs/api/day/runs?date={DAY}");
    let (code, _, t) = r.call("GET", &list, Some(&helper), false, None).await;
    assert_eq!(code, 200, "{t}");
    assert_eq!(parse(&t)["data"]["runs"][0]["id"], "nr1", "{t}");

    let (code, _, t) = r.call("GET", &man, Some(&helper), false, None).await;
    assert_eq!(code, 200, "{t}");
    let v = parse(&t)["data"].clone();
    assert_eq!(v["role"], "helper");
    let kid = &v["kids"][0];
    assert_eq!(kid["name"], "Nocturne Kid");
    for k in ["allergy", "contacts", "pickups", "paid", "unmet"] {
        assert!(kid.get(k).is_none(), "helper sees no {k}: {t}");
    }
    for s in ["peanut", "Nocturne Aunt", "Nocturne Uncle", "+15550100"] {
        assert!(!t.contains(s), "helper body leaks {s}: {t}");
    }
    let leg = v["legs"][0]["id"].as_str().expect("a leg").to_string();
    let count = format!("/p/runs/api/day/runs/{run}/legs/{leg}/count");
    let body = Some(r#"{"counted":1,"key":"k1","client":"c1"}"#);
    let (code, _, t) = r.call("POST", &count, Some(&helper), true, body).await;
    assert_eq!(
        (code, parse(&t)["replay"].as_bool()),
        (200, Some(false)),
        "{t}"
    );
    let (code, _, t) = r.call("POST", &count, Some(&helper), true, body).await;
    assert_eq!(
        (code, parse(&t)["replay"].as_bool()),
        (200, Some(true)),
        "{t}"
    );
    let check = format!("/p/runs/api/day/runs/{run}/checks");
    let b = format!(r#"{{"dependent":"nk1","leg":"{leg}","dir":"in","key":"k2","client":"c1"}}"#);
    let (code, _, t) = r.call("POST", &check, Some(&helper), true, Some(&b)).await;
    assert_eq!(code, 403, "helper may not check in: {t}");

    let (code, _, t) = r.call("GET", &man, Some(&sup), false, None).await;
    assert_eq!(code, 200, "{t}");
    let v = parse(&t)["data"].clone();
    assert_eq!(v["role"], "supervisor");
    let kid = &v["kids"][0];
    assert_eq!(kid["allergy"][0], "peanut", "{t}");
    assert_eq!(kid["contacts"][0]["name"], "Nocturne Aunt", "{t}");
    assert_eq!(kid["pickups"][0]["name"], "Nocturne Uncle", "{t}");
    assert_eq!(
        kid["pickups"][0]["phone"], "",
        "pickup persons carry no phone: {t}"
    );
    assert_eq!(v["legs"][0]["counted"], 1, "{t}");
    let (code, _, t) = r.call("POST", &check, Some(&sup), true, Some(&b)).await;
    assert_eq!(code, 200, "supervisor checks in: {t}");
}
