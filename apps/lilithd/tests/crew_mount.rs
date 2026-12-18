//! DD-10W: lilithd serves the crew plugin (feature `crew`, implies `runs`) and feeds its
//! cap to the runs plugin. A Nocturne run with no certified adults takes no seat and its
//! readiness check `crew.adults` is red (so a switch needing it stays off); one fit adult
//! assigned (minimum lowered to one) lets a member hold a seat and turns the check green.
#![cfg(feature = "crew")]

mod readiness_fx;
use crate::rig;

use rig::{parse, Rig, Who};

/// A switch needing `crew.adults`, turned on: the status code.
async fn try_switch(r: &mut Rig, owner: &Who) -> u16 {
    let main = r.app.clone();
    readiness_fx::mount(r);
    r.booted
        .state
        .readiness
        .switch("t10.booking", "Take Nocturne bookings", &["crew.adults"]);
    let on = Some(r#"{"on":true}"#);
    let (code, v) =
        readiness_fx::call(r, "PUT", "/admin/api/switches/t10.booking", owner, on).await;
    let sw = "/admin/api/switches/booking.enabled";
    let (real, _) = readiness_fx::call(r, "PUT", sw, owner, on).await;
    assert_eq!(real, code, "A1-05: Take bookings needs crew.adults too");
    r.app = main;
    if code == 409 {
        assert!(v["red"].to_string().contains("crew.adults"), "{v}");
    }
    code
}

/// Staff open one Nocturne run with bookings on; its id.
async fn open_run(r: &Rig, owner: &Who) -> String {
    let tpl = r#"{"name":"Nocturne Friday","weekdays":[5],"start_min":1260,
        "from_day":"2031-06-06","to_day":"2031-06-07","tz":"America/New_York","active":true}"#;
    let url = "/p/runs/api/admin/templates";
    let (code, _, t) = r.call("POST", url, Some(owner), true, Some(tpl)).await;
    assert_eq!(code, 200, "{t}");
    let id = parse(&t)["data"].as_str().unwrap().to_string();
    // Booking on as the Readiness switch sets it (A1-05). Not through the route: the check
    // registry is process-wide, so a parallel test's crew.adults could turn it red here.
    lilithd::wire::runs::follow(&r.booted.state.store, true).unwrap();
    let gen = format!("{url}/{id}/generate");
    let (code, _, t) = r.call("POST", &gen, Some(owner), true, None).await;
    assert_eq!(code, 200, "{t}");
    let run = parse(&t)["data"][0].as_str().unwrap().to_string();
    let edit = format!("/p/runs/api/admin/runs/{run}");
    let (code, _, t) = r
        .call("PUT", &edit, Some(owner), true, Some(r#"{"open":true}"#))
        .await;
    assert_eq!(code, 200, "{t}");
    run
}

#[tokio::test]
async fn crew_caps_runs_and_guards_readiness() {
    let mut r = rig::rig();
    let p = &r.booted.state.plugins;
    assert!(p.ids().iter().any(|id| id == "crew"), "crew registered");
    p.enable("runs").unwrap();
    p.enable("crew").unwrap();
    let (code, _, t) = r.call("GET", "/p/crew/ping", None, false, None).await;
    assert_eq!((code, t.as_str()), (200, "crew ok"));
    let owner = r.owner();
    let member = r.editor(&owner);
    let run = open_run(&r, &owner).await;
    let hold = format!("/p/runs/api/runs/{run}/hold");
    let mine = format!(r#"{{"dependent":"{}"}}"#, member.user);
    let (code, _, t) = r
        .call("POST", &hold, Some(&member), true, Some(&mine))
        .await;
    assert_eq!(code, 409, "no crew = no seats: {t}");
    assert_eq!(try_switch(&mut r, &owner).await, 409, "crew.adults red");

    let one = "UPDATE crew_config SET value = '1' WHERE key = 'min_adults'";
    r.booted.state.store.write(|c| c.execute(one, ())).unwrap();
    let ada = r#"{"name":"Ada Nocturne","tier":"adult"}"#;
    let (code, _, t) = r
        .call("POST", "/p/crew/api/members", Some(&owner), true, Some(ada))
        .await;
    assert_eq!(code, 200, "{t}");
    let who = parse(&t)["id"].as_str().unwrap().to_string();
    let cert = r#"{"kind":"background","expires":"2040-01-01"}"#;
    let url = format!("/p/crew/api/members/{who}/certs");
    let (code, _, t) = r.call("POST", &url, Some(&owner), true, Some(cert)).await;
    assert_eq!(code, 200, "{t}");
    let put = format!(r#"{{"member":"{who}","role":"lead"}}"#);
    let url = format!("/p/crew/api/runs/{run}/crew");
    let (code, _, t) = r.call("POST", &url, Some(&owner), true, Some(&put)).await;
    assert_eq!(code, 200, "{t}");

    let (code, _, t) = r
        .call("POST", &hold, Some(&member), true, Some(&mine))
        .await;
    assert_eq!(code, 200, "a fit adult opens seats: {t}");
    assert_eq!(try_switch(&mut r, &owner).await, 200, "crew.adults green");
}
