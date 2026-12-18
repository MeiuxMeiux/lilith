//! A1-05: one real switch for taking bookings. The Readiness switch "Take bookings"
//! (`booking.enabled`) is what holds read: off (never set) refuses a hold, on lets it, off
//! again closes. The runs config route refuses `booking_enabled`. A member gets 403 on the
//! switch, a stranger 401. (Red checks refusing it: crew_mount.rs, where it needs crew.adults.)
#![cfg(all(feature = "runs", not(feature = "crew")))]

use crate::rig;
use rig::parse;

const SW: &str = "/admin/api/switches/booking.enabled";

#[tokio::test]
async fn the_readiness_switch_alone_opens_and_closes_booking() {
    let r = rig::rig();
    r.booted.state.plugins.enable("runs").unwrap();
    let owner = r.owner();
    let member = r.editor(&owner);
    let tpl = r#"{"name":"Nocturne Sunday","weekdays":[0],"start_min":660,
        "from_day":"2031-06-01","to_day":"2031-06-01","tz":"America/New_York","active":true}"#;
    let url = "/p/runs/api/admin/templates";
    let (_, _, t) = r.call("POST", url, Some(&owner), true, Some(tpl)).await;
    let id = parse(&t)["data"].as_str().unwrap().to_string();
    let (_, _, t) = r
        .call(
            "POST",
            &format!("{url}/{id}/generate"),
            Some(&owner),
            true,
            None,
        )
        .await;
    let run = parse(&t)["data"][0].as_str().unwrap().to_string();
    let open = Some(r#"{"open":true}"#);
    let (code, _, t) = r
        .call(
            "PUT",
            &format!("/p/runs/api/admin/runs/{run}"),
            Some(&owner),
            true,
            open,
        )
        .await;
    assert_eq!(code, 200, "{t}");
    let hold = format!("/p/runs/api/runs/{run}/hold");
    let mine = format!(r#"{{"dependent":"{}"}}"#, member.user);
    let (code, _, t) = r
        .call("POST", &hold, Some(&member), true, Some(&mine))
        .await;
    assert_eq!(code, 403, "switch never set = off: {t}");

    let cfg = "/p/runs/api/admin/config/booking_enabled";
    let (code, _, t) = r
        .call("PUT", cfg, Some(&owner), true, Some(r#"{"value":"true"}"#))
        .await;
    assert_eq!(code, 422, "the config route no longer opens booking: {t}");
    assert!(t.contains("use_readiness"), "{t}");
    let on = Some(r#"{"on":true}"#);
    let (code, _, _) = r.call("PUT", SW, None, true, on).await;
    assert_eq!(code, 401, "stranger");
    let (code, _, _) = r.call("PUT", SW, Some(&member), true, on).await;
    assert_eq!(code, 403, "member");
    let (code, _, t) = r
        .call("POST", &hold, Some(&member), true, Some(&mine))
        .await;
    assert_eq!(code, 403, "still off: {t}");

    let (code, _, t) = r.call("PUT", SW, Some(&owner), true, on).await;
    assert_eq!(code, 200, "no red checks: {t}");
    let (code, _, t) = r
        .call("POST", &hold, Some(&member), true, Some(&mine))
        .await;
    assert_eq!(code, 200, "on = holds: {t}");

    let (code, _, t) = r
        .call("PUT", SW, Some(&owner), true, Some(r#"{"on":false}"#))
        .await;
    assert_eq!(code, 200, "{t}");
    let (_, _, t) = r
        .call("GET", "/p/runs/api/admin/config", Some(&owner), false, None)
        .await;
    assert_eq!(
        parse(&t)["data"]["booking_enabled"],
        false,
        "off closes: {t}"
    );
}
