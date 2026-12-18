//! A1-07: the owner sets his private ICS address at `/p/calendar/admin/import`. Reads
//! need `calendar.manage`; writes also need CSRF and a fresh step-up. The address never
//! comes back in an answer or the audit log. Imported busy time (start and end only)
//! blocks the day on the request form; clearing the address reopens it. No real egress:
//! the sync runs over a canned fetch.
#![cfg(all(feature = "calendar", feature = "intake"))]

use std::sync::Arc;

use lilith_plugin_calendar::{Calendar, Fetch, FetchFail};
use lilith_plugin_intake::Intake;
use lilithd::wire::calendar::{feed, VaultSeal};

use crate::rig;

const AT: &str = "/p/calendar/admin/import";
const URL: &str =
    "https://calendar.google.com/calendar/ical/nocturne%40example/private-s3cr3t/basic.ics";
/// Sat 2026-11-21 05:00 New York.
const NOW: i64 = 1_795_255_200_000;
const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nSUMMARY:Private\r\n\
DTSTART;VALUE=DATE:20261204\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
const REQ: &str = r#"{"tz":"America/New_York","requests":{"enabled":true,"lead_hours":48,
  "horizon_months":12,"per_day":1,"days":"tue,wed,thu,fri,sat,sun"}}"#;

struct Canned;
impl Fetch for Canned {
    fn get(&self, _url: &str) -> Result<Vec<u8>, FetchFail> {
        Ok(ICS.as_bytes().to_vec())
    }
}

fn body(url: &str) -> String {
    serde_json::json!({ "url": url }).to_string()
}

#[tokio::test]
async fn owner_sets_and_clears_the_address_and_busy_days_follow() {
    let r = rig::rig();
    for p in ["calendar", "intake"] {
        r.booted.state.plugins.enable(p).unwrap();
    }
    let owner = r.owner();
    let put = body(URL);
    assert_eq!(
        r.call("GET", AT, None, false, None).await.0,
        401,
        "anonymous"
    );
    let ed = r.step_up(&r.editor(&owner));
    assert_eq!(
        r.call("GET", AT, Some(&ed), false, None).await.0,
        403,
        "editor"
    );
    let (code, _, text) = r.call("PUT", AT, Some(&ed), true, Some(&put)).await;
    assert_eq!(code, 403, "editor write: {text}");
    let (code, _, text) = r.call("PUT", AT, Some(&owner), true, Some(&put)).await;
    assert_eq!((code, text.contains("step_up")), (401, true), "{text}");
    let fresh = r.step_up(&owner);
    assert_eq!(
        r.call("PUT", AT, Some(&fresh), false, Some(&put)).await.0,
        403,
        "no CSRF"
    );
    let bad = body("http://169.254.169.254/latest");
    assert_eq!(
        r.call("PUT", AT, Some(&fresh), true, Some(&bad)).await.0,
        422
    );

    let (code, _, text) = r.call("PUT", AT, Some(&fresh), true, Some(&put)).await;
    assert_eq!(code, 200, "{text}");
    assert!(
        !text.contains("s3cr3t"),
        "the address never comes back: {text}"
    );
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        (v["set"].as_bool(), v["state"].as_str()),
        (Some(true), Some("failing"))
    );

    let st = r.booted.state.store.clone();
    let cal = Calendar::new(st.clone(), Arc::new(|| NOW), "Nocturne", "localhost");
    let tz = lilith_plugin_calendar::zone("America/New_York");
    let seal = VaultSeal(r.booted.wiring.clone());
    cal.sync(&Canned, &seal, &tz).unwrap();
    let (code, _, text) = r.call("GET", AT, Some(&owner), false, None).await;
    assert_eq!(code, 200, "a read needs no step-up");
    assert!(
        text.contains(r#""count":1"#) && !text.contains("s3cr3t"),
        "{text}"
    );

    let s2 = st.clone();
    let intake = Intake::with_clock(st.clone(), Arc::new(|| Some(REQ.into())), Arc::new(|| NOW))
        .with_busy(Arc::new(move |a, b| feed::busy(&s2, a, b)));
    let day = |d: &str| {
        let grid = intake.availability(d.parse().unwrap(), 1).unwrap();
        grid[0].1
    };
    assert_eq!((day("2026-12-03"), day("2026-12-04")), ("open", "blocked"));

    let (code, _, text) = r.call("DELETE", AT, Some(&fresh), true, None).await;
    assert_eq!(code, 200, "{text}");
    assert!(text.contains(r#""set":false"#), "{text}");
    assert_eq!(day("2026-12-04"), "open", "clearing reopens the day");

    let q = "SELECT COUNT(*), COALESCE(SUM(instr(data, 's3cr3t') > 0), 0) FROM audit_log
             WHERE action LIKE 'calendar.import.%'";
    let (rows, leaks) = st.read(|c| c.one::<(i64, i64)>(q, [])).unwrap();
    assert_eq!(
        (rows, leaks),
        (2, 0),
        "set + clear audited, never the address"
    );
}
