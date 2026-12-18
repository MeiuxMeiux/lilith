//! W6-07c seasons API: settings.edit live (an editor gets 403), CSRF on PUT, AA failure
//! is a 422 naming the pair, overlap is a 422, a save writes a new revision + audit row.
#![cfg(feature = "content")]

use crate::rig;

use lilith_skin::MonthDay;
use lilithd::site::season::{fix_today, month_day};
use rig::{parse, rig, Rig, Who};

const URL: &str = "/admin/api/seasons";

fn season(id: &str, start: (u8, u8), end: (u8, u8), dark_accent: &str) -> String {
    format!(
        r##"{{"id":"{id}","name":"Winter","start":{{"month":{},"day":{}}},"end":{{"month":{},"day":{}}},
        "dark":{{"accent":"{dark_accent}","scrim":"#0a0f1a"}},"light":{{"accent":"#1d4f91","scrim":"#f7fbff"}},"banner":"Hi"}}"##,
        start.0, start.1, end.0, end.1
    )
}

async fn put(r: &Rig, w: &Who, csrf: bool, seasons: &[String]) -> (u16, serde_json::Value) {
    let body = format!(r#"{{"seasons":[{}]}}"#, seasons.join(","));
    let (code, _, text) = r.call("PUT", URL, Some(w), csrf, Some(&body)).await;
    (code, serde_json::from_str(&text).unwrap_or_default())
}

fn count(r: &Rig, sql: &str) -> i64 {
    let store = &r.booted.state.store;
    store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
}

#[tokio::test]
async fn editor_is_refused_and_csrf_is_required() {
    let r = rig();
    let owner = r.owner();
    let editor = r.editor(&owner);
    assert_eq!(r.call("GET", URL, Some(&editor), false, None).await.0, 403);
    let ok = season("winter", (12, 20), (1, 5), "#7AB8FF");
    assert_eq!(
        put(&r, &editor, true, std::slice::from_ref(&ok)).await.0,
        403
    );
    assert_eq!(put(&r, &owner, false, &[ok]).await.0, 403, "no CSRF token");
    assert_eq!(r.call("GET", URL, None, false, None).await.0, 401);
}

#[tokio::test]
async fn aa_failure_and_overlap_are_422() {
    let r = rig();
    let owner = r.owner();
    let (code, v) = put(
        &r,
        &owner,
        true,
        &[season("winter", (12, 20), (1, 5), "#202020")],
    )
    .await;
    assert_eq!(code, 422, "{v}");
    assert_eq!(v["error"], "contrast");
    assert_eq!(v["variant"], "dark");
    assert_eq!(v["pair"], serde_json::json!(["on-accent", "accent"]));
    assert!(
        v["detail"]
            .as_str()
            .unwrap()
            .contains("on-accent on accent"),
        "{v}"
    );
    let a = season("winter", (12, 20), (1, 5), "#7AB8FF");
    let b = season("newyear", (1, 1), (1, 10), "#7AB8FF");
    let (code, v) = put(&r, &owner, true, &[a, b]).await;
    assert_eq!((code, v["error"].as_str()), (422, Some("overlap")), "{v}");
    let bad = season("Bad Id", (1, 1), (1, 2), "#7AB8FF");
    assert_eq!(put(&r, &owner, true, &[bad]).await.1["error"], "invalid");
    let revs = "SELECT count(*) FROM plugin_settings_revs WHERE plugin = 'site'";
    assert_eq!(count(&r, revs), 0, "nothing stored on a refusal");
}

#[tokio::test]
async fn save_stores_a_revision_and_audits_ids() {
    let r = rig();
    let owner = r.owner();
    fix_today(Some(MonthDay::new(1, 2)));
    let seasons = [
        season("winter", (12, 20), (1, 5), "#7AB8FF"),
        season("spring", (3, 1), (3, 31), "#7AB8FF"),
    ];
    let (code, v) = put(&r, &owner, true, &seasons).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(
        (v["active"].as_str(), v["today"].as_str()),
        (Some("winter"), Some("01-02"))
    );
    let (_, _, text) = r.call("GET", URL, Some(&owner), false, None).await;
    let got = parse(&text);
    assert_eq!(got["seasons"].as_array().unwrap().len(), 2);
    assert_eq!(got["seasons"][1]["id"], "spring");
    let row = r.booted.state.store.read(|c| {
        c.one::<(String, String)>(
            "SELECT actor, data FROM audit_log WHERE action = 'site.seasons'",
            [],
        )
    });
    let (actor, data) = row.unwrap();
    assert_eq!(actor, owner.user.to_string());
    assert_eq!(
        parse(&data)["detail"],
        serde_json::json!(["winter", "spring"])
    );
    assert_eq!(put(&r, &owner, true, &[]).await.0, 200);
    let revs = "SELECT count(*) FROM plugin_settings_revs WHERE plugin = 'site'";
    assert_eq!(count(&r, revs), 2, "a new revision per save");
}

#[test]
fn utc_month_day() {
    assert_eq!(month_day(0), MonthDay::new(1, 1));
    assert_eq!(month_day(1_763_600_000_000), MonthDay::new(11, 20)); // 2025-11-20
    assert_eq!(month_day(951_782_400_000), MonthDay::new(2, 29)); // 2000-02-29
    assert_eq!(month_day(1_767_225_599_999), MonthDay::new(12, 31)); // 2025-12-31 23:59
}
