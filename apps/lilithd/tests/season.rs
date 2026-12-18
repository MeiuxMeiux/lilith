//! W6-07c seasons on the site (temp dir, pinned clock): an active season stamps
//! `data-season` + its sheet link, the sheet serves immutable with the right body; outside
//! the window the page is byte-identical to no season; year wrap; a skin switch that breaks
//! AA skips the season (stored untouched); a PUT never leaves a stale page in the cache.
#![cfg(feature = "content")]

use crate::rig;
mod skin_page;

use lilith_skin::MonthDay;
use lilithd::site::season::fix_today;
use rig::{parse, rig, Rig, Who};
use skin_page::{get, settings, site_on};

const URL: &str = "/admin/api/seasons";

fn winter(dark_accent: &str) -> String {
    format!(
        r##"{{"id":"winter","name":"Winter","start":{{"month":12,"day":20}},"end":{{"month":1,"day":5}},
        "dark":{{"accent":"{dark_accent}","scrim":"#0a0f1a"}},"light":{{"accent":"#1d4f91","scrim":"#f7fbff"}},"banner":null}}"##
    )
}

async fn put(r: &Rig, w: &Who, seasons: &[String]) -> (u16, serde_json::Value) {
    let body = format!(r#"{{"seasons":[{}]}}"#, seasons.join(","));
    let (code, _, text) = r.call("PUT", URL, Some(w), true, Some(&body)).await;
    (code, parse(&text))
}

fn day(m: u8, d: u8) {
    fix_today(Some(MonthDay::new(m, d)));
}

/// The season sheet href in a page, if any.
fn sheet(html: &str) -> Option<String> {
    let at = html.find("href=\"/assets/season/")? + 6;
    Some(html[at..at + html[at..].find('"')?].to_string())
}

#[tokio::test]
async fn active_season_links_its_sheet_and_outside_is_byte_identical() {
    let r = rig();
    let owner = site_on(&r).await;
    day(7, 1);
    let (_, plain, _) = get(&r, "/", "").await;
    assert!(!plain.contains("data-season") && sheet(&plain).is_none());
    assert_eq!(put(&r, &owner, &[winter("#7AB8FF")]).await.0, 200);
    let (_, outside, _) = get(&r, "/", "").await;
    assert_eq!(outside, plain, "outside the window: identical bytes");
    for (m, d) in [(12, 20), (12, 31), (1, 1), (1, 5)] {
        day(m, d);
        let (_, html, _) = get(&r, "/", "").await;
        assert!(html.contains(" data-season=\"winter\""), "{m}/{d}");
        let href = sheet(&html).expect("season sheet link");
        let (code, res, css) = r.call("GET", &href, None, false, None).await;
        assert_eq!(code, 200, "{href}");
        let h = |k: &str| res.headers()[k].to_str().unwrap().to_string();
        assert!(h("cache-control").contains("immutable"));
        assert!(h("content-type").starts_with("text/css"));
        assert!(
            css.contains("[data-season=\"winter\"]{--li-accent:#7ab8ff;"),
            "{css}"
        );
    }
    for (m, d) in [(12, 19), (1, 6)] {
        day(m, d);
        assert_eq!(get(&r, "/", "").await.1, plain, "{m}/{d}: year wrap edge");
    }
    let (code, _, _) = r
        .call(
            "GET",
            "/assets/season/0000000000000000.css",
            None,
            false,
            None,
        )
        .await;
    assert_eq!(code, 404);
}

#[tokio::test]
async fn put_evicts_the_cached_page() {
    let r = rig();
    let owner = site_on(&r).await;
    day(12, 25);
    assert_eq!(put(&r, &owner, &[winter("#7AB8FF")]).await.0, 200);
    let one = sheet(&get(&r, "/", "").await.1).unwrap();
    assert_eq!(put(&r, &owner, &[winter("#8fc4ff")]).await.0, 200);
    let two = sheet(&get(&r, "/", "").await.1).unwrap();
    assert_ne!(
        one, two,
        "a changed season is a new sheet, not a stale page"
    );
    assert_eq!(r.call("GET", &one, None, false, None).await.0, 404);
    let (code, _, css) = r.call("GET", &two, None, false, None).await;
    assert!(code == 200 && css.contains("#8fc4ff"));
    assert_eq!(put(&r, &owner, &[]).await.0, 200);
    assert!(!get(&r, "/", "").await.1.contains("data-season"));
}

#[tokio::test]
async fn skin_switch_that_breaks_aa_skips_the_season() {
    let r = rig();
    let owner = site_on(&r).await;
    day(3, 10);
    let spring = r##"{"id":"spring","name":"Spring","start":{"month":3,"day":1},"end":{"month":3,"day":31},
        "dark":{"accent-text":"#848484"},"light":{"accent-text":"#a63a08"},"banner":null}"##;
    assert_eq!(put(&r, &owner, &[spring.to_string()]).await.0, 200);
    assert!(get(&r, "/", "").await.1.contains("data-season=\"spring\""));
    let paper = r#"{"default":{"pack":"paper"},"mode_default":"auto","user_choice":"on"}"#;
    assert_eq!(settings(&r, &owner, paper).await, 200);
    let (_, html, _) = get(&r, "/", "").await;
    assert!(!html.contains("data-season"), "skipped on a skin it fails");
    let (_, _, text) = r.call("GET", URL, Some(&owner), false, None).await;
    assert_eq!(
        parse(&text)["seasons"][0]["id"],
        "spring",
        "stored untouched"
    );
    let (code, v) = put(&r, &owner, &[spring.to_string()]).await;
    assert_eq!((code, v["error"].as_str()), (422, Some("contrast")), "{v}");
    let back = r#"{"default":{"pack":"nocturne"},"mode_default":"auto","user_choice":"on"}"#;
    assert_eq!(settings(&r, &owner, back).await, 200);
    assert!(get(&r, "/", "").await.1.contains("data-season=\"spring\""));
}
