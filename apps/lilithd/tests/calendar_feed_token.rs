//! OH-36: the owner mints the private calendar feed URL. `POST
//! /p/calendar/admin/feed-token` needs a session (401), CSRF (403), `calendar.manage`
//! (an editor: 403) and a fresh step-up (401); the answer is the feed path and URL, once,
//! no-store. The URL serves the ICS feed; a second mint kills the first URL (404). The
//! audit row never carries the token.
#![cfg(feature = "calendar")]

use crate::rig;

use rig::parse;

const MINT: &str = "/p/calendar/admin/feed-token";

#[tokio::test]
async fn owner_mints_a_feed_url_and_a_new_one_kills_the_old() {
    let r = rig::rig();
    r.booted.state.plugins.enable("calendar").unwrap();
    let owner = r.owner();

    let (code, _, _) = r.call("POST", MINT, None, false, Some("{}")).await;
    assert_eq!(code, 401, "anonymous");
    let fresh = r.step_up(&owner);
    let (code, _, _) = r.call("POST", MINT, Some(&fresh), false, Some("{}")).await;
    assert_eq!(code, 403, "no CSRF");
    let (code, _, text) = r.call("POST", MINT, Some(&owner), true, Some("{}")).await;
    assert_eq!(code, 401, "not stepped up: {text}");
    assert!(text.contains("step_up"), "{text}");
    let ed = r.step_up(&r.editor(&owner));
    let (code, _, _) = r.call("POST", MINT, Some(&ed), true, Some("{}")).await;
    assert_eq!(code, 403, "an editor lacks calendar.manage");

    let (code, res, text) = r.call("POST", MINT, Some(&fresh), true, Some("{}")).await;
    assert_eq!(code, 200, "{text}");
    let cache = res
        .headers()
        .get("cache-control")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(cache.contains("no-store"), "{cache}");
    let v = parse(&text);
    let first = v["path"].as_str().unwrap().to_string();
    assert!(
        first.starts_with("/p/calendar/feed/") && first.ends_with(".ics"),
        "{v}"
    );
    assert!(v["url"].as_str().unwrap().ends_with(&first), "{v}");

    let (code, res, body) = r.call("GET", &first, None, false, None).await;
    assert_eq!(code, 200, "the URL serves the feed anonymously");
    let ct = res.headers().get("content-type").unwrap().to_str().unwrap();
    assert!(ct.starts_with("text/calendar"), "{ct}");
    assert!(body.contains("BEGIN:VCALENDAR"), "{body}");

    let (code, _, text) = r.call("POST", MINT, Some(&fresh), true, Some("{}")).await;
    assert_eq!(code, 200, "{text}");
    let second = parse(&text)["path"].as_str().unwrap().to_string();
    assert_ne!(first, second);
    assert_eq!(
        r.call("GET", &first, None, false, None).await.0,
        404,
        "old URL dead"
    );
    assert_eq!(r.call("GET", &second, None, false, None).await.0, 200);

    let token = second
        .trim_start_matches("/p/calendar/feed/")
        .trim_end_matches(".ics");
    let q = "SELECT COUNT(*), COALESCE(SUM(instr(data, ?1) > 0), 0) FROM audit_log
             WHERE action = 'calendar.feed.rotate'";
    let st = &r.booted.state.store;
    let (rows, leaks) = st.read(|c| c.one::<(i64, i64)>(q, [token])).unwrap();
    assert_eq!(
        (rows, leaks),
        (2, 0),
        "one audit row per mint, never the token"
    );
}
