//! DD-06: lilithd wires the runs plugin behind feature `runs` (off by default).
//! Off = not compiled in: `/p/runs` answers 404 and no `runs_` table exists.
//! On = registered but disabled (404, no tables) until enabled; then staff make a Nocturne
//! template, open a run and the booking switch, a member holds a seat for themself through
//! the real host, staff mark it paid by hand and it confirms (without `crew`: with it a run
//! with no crew takes no seat; see crew_mount.rs). With `waivers` too, a
//! published waiver the member has not signed holds the seat at 409 until they sign.
#![cfg_attr(feature = "crew", allow(dead_code))] // the end-to-end test is off there

use crate::rig;
#[path = "runs_switch.rs"]
mod runs_switch;

use rig::Rig;

const TABLES: &str = "SELECT COUNT(*) FROM sqlite_master WHERE name LIKE 'runs\\_%' ESCAPE '\\'";

fn count(r: &Rig, q: &str) -> i64 {
    let store = &r.booted.state.store;
    store.read(|c| Ok(c.one::<(i64,)>(q, ())?.0)).unwrap()
}

#[cfg(not(feature = "runs"))]
#[tokio::test]
async fn feature_off_is_no_routes_and_no_tables() {
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    assert!(!p.ids().iter().any(|id| id == "runs"), "not compiled in");
    let owner = r.owner();
    for url in ["/p/runs/ping", "/p/runs/api/runs"] {
        let (code, _, _) = r.call("GET", url, Some(&owner), false, None).await;
        assert_eq!(code, 404, "{url}");
    }
    assert_eq!(count(&r, TABLES), 0, "runs tables without the feature");
}

// With `crew` a run with no crew caps at 0 seats: that path is crew_mount.rs.
#[cfg(all(feature = "runs", not(feature = "crew")))]
#[tokio::test]
async fn a_nocturne_run_books_end_to_end() {
    use rig::parse;
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    assert!(p.ids().iter().any(|id| id == "runs"), "registered");
    assert!(!p.is_enabled("runs").unwrap(), "off until enabled");
    let (code, _, _) = r.call("GET", "/p/runs/ping", None, false, None).await;
    assert_eq!(code, 404, "disabled = 404");
    assert_eq!(count(&r, TABLES), 0, "disabled = no tables");
    p.enable("runs").unwrap();
    assert!(count(&r, TABLES) > 0, "enabled = migrated");
    let owner = r.owner();
    let member = r.editor(&owner);
    let tpl = r#"{"name":"Nocturne Sunday","weekdays":[0],"start_min":660,
        "from_day":"2031-06-01","to_day":"2031-06-08","tz":"America/New_York","active":true}"#;
    let url = "/p/runs/api/admin/templates";
    let (code, _, t) = r.call("POST", url, Some(&member), true, Some(tpl)).await;
    assert_eq!(code, 403, "staff only: {t}");
    let (code, _, t) = r.call("POST", url, Some(&owner), true, Some(tpl)).await;
    assert_eq!(code, 200, "{t}");
    let id = parse(&t)["data"].as_str().unwrap().to_string();
    let gen = format!("{url}/{id}/generate");
    let (code, _, t) = r.call("POST", &gen, Some(&owner), true, None).await;
    assert_eq!(code, 200, "{t}");
    let run = parse(&t)["data"][0].as_str().unwrap().to_string();
    let edit = format!("/p/runs/api/admin/runs/{run}");
    let open = Some(r#"{"open":true}"#);
    let (code, _, t) = r.call("PUT", &edit, Some(&owner), true, open).await;
    assert_eq!(code, 200, "{t}");
    let on = Some(r#"{"on":true}"#);
    let sw = "/admin/api/switches/booking.enabled";
    let (code, _, t) = r.call("PUT", sw, Some(&owner), true, on).await;
    assert_eq!(code, 200, "{t}");
    let me = member.user.to_string();
    let hold = format!("/p/runs/api/runs/{run}/hold");
    let other = r#"{"dependent":"someone-else"}"#;
    let (code, _, t) = r
        .call("POST", &hold, Some(&member), true, Some(other))
        .await;
    assert_eq!(code, 403, "not their dependent: {t}");
    let mine = format!(r#"{{"dependent":"{me}"}}"#);
    let (code, _, t) = r
        .call("POST", &hold, Some(&member), true, Some(&mine))
        .await;
    assert_eq!(code, 200, "{t}");
    let seat = parse(&t)["data"]["id"].as_str().unwrap().to_string();
    let (code, _, t) = r.call("GET", "/p/runs/api/runs", None, false, None).await;
    assert_eq!(code, 200, "{t}");
    assert!(t.contains("\"seats_left\":9") && !t.contains(&me), "{t}");
    let paid = format!("/p/runs/api/admin/seats/{seat}/paid");
    let cash = Some(r#"{"method":"cash","cents":10000,"note":"Nocturne desk"}"#);
    let (code, _, t) = r.call("POST", &paid, Some(&owner), true, cash).await;
    assert_eq!(code, 200, "{t}");
    let confirm = format!("/p/runs/api/seats/{seat}/confirm");
    for c in [
        "waiver",
        "venue_member",
        "venue_waiver",
        "emergency",
        "pickup",
    ] {
        let tick = format!("/p/runs/api/admin/seats/{seat}/checks/{c}");
        let (code, _, t) = r
            .call("POST", &tick, Some(&owner), true, Some(r#"{"ok":true}"#))
            .await;
        assert_eq!(code, 200, "staff ticks {c}: {t}");
    }
    #[cfg(feature = "waivers")]
    waiver_gate(&r, &owner, &member, &confirm).await;
    let (code, _, t) = r.call("POST", &confirm, Some(&member), true, None).await;
    assert_eq!(code, 200, "{t}");
    assert_eq!(parse(&t)["data"]["state"], "confirmed", "{t}");
}

/// With waivers: a published, unsigned waiver refuses the confirm (409); signing opens it.
#[cfg(all(feature = "runs", not(feature = "crew"), feature = "waivers"))]
async fn waiver_gate(r: &Rig, owner: &rig::Who, member: &rig::Who, confirm: &str) {
    use rig::parse;
    r.booted.state.plugins.enable("waivers").unwrap();
    let doc = r#"{"slug":"night-run","title":"Nocturne night run release"}"#;
    let (code, _, t) = r
        .call("POST", "/p/waivers/api/docs", Some(owner), true, Some(doc))
        .await;
    assert_eq!(code, 200, "{t}");
    let did = parse(&t)["id"].as_str().unwrap().to_string();
    let url = format!("/p/waivers/api/admin/docs/{did}/versions");
    let draft = r#"{"body_md":"Nocturne runs are after dark.","valid_days":3650}"#;
    let (code, _, t) = r.call("POST", &url, Some(owner), true, Some(draft)).await;
    assert_eq!(code, 200, "{t}");
    let up = r.step_up(owner);
    let publ = format!("{url}/1/publish");
    let (code, _, t) = r.call("POST", &publ, Some(&up), true, Some("{}")).await;
    assert_eq!(code, 200, "{t}");
    let (code, _, t) = r.call("POST", confirm, Some(member), true, None).await;
    assert_eq!(code, 409, "unsigned waiver gates the seat: {t}");
    let me = member.user.to_string();
    let sign = format!(
        r#"{{"n":1,"dependent":"{me}","typed_name":"Ada Nocturne","sig_path":"M1 1l2 2","initials":{{}}}}"#
    );
    let post = "/p/waivers/api/docs/night-run/sign";
    let (code, _, t) = r.call("POST", post, Some(member), true, Some(&sign)).await;
    assert_eq!(code, 200, "{t}");
}
