//! DS-10: `next_event` and `events_list` pages get live cards from the events plugin:
//! drafts, private kinds and private notes never show; past/upcoming split by time;
//! cancelled stays listed, struck; an edit re-renders the cached page.
#![cfg(all(feature = "content", feature = "events"))]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig, Who};
use serde_json::{json, Value};

const DAY: i64 = 86_400_000;

async fn page(r: &Rig, path: &str) -> String {
    let (code, _, html) = r.call("GET", path, None, false, None).await;
    assert_eq!(code, 200, "{html}");
    html
}

/// Create an event (rows start as drafts), then set its status and public flag.
async fn event(r: &Rig, who: &Who, title: &str, kind: &str, at: i64, status: &str) -> String {
    let mut ev = json!({"title": title, "kind": kind, "starts_at": at, "tz": "Europe/Berlin",
        "city": "Berlin", "ticket_url": "https://tickets.example/n", "public": true,
        "status": status, "notes_private": "door code 4411"});
    let url = "/p/events/admin/events";
    let (code, _, body) = r
        .call("POST", url, Some(who), true, Some(&ev.to_string()))
        .await;
    assert_eq!(code, 200, "{body}");
    let id = serde_json::from_str::<Value>(&body).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    ev["status"] = json!(status);
    let put = format!("{url}/{id}");
    let (code, _, body) = r
        .call("POST", &put, Some(who), true, Some(&ev.to_string()))
        .await;
    assert_eq!(code, 200, "{body}");
    id
}

#[tokio::test]
async fn event_blocks_show_only_public_dates_and_follow_edits() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    for p in ["content", "events"] {
        let url = format!("/admin/api/plugins/{p}");
        let on = Some("{\"enabled\":true}");
        assert_eq!(
            r.call("PUT", &url, Some(&owner), true, on).await.0,
            200,
            "{p}"
        );
    }
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let (tree, revs) = (
        Tree::new(store.clone(), clock.clone()),
        Revisions::new(store, clock),
    );
    let blocks = [
        (
            "dates",
            json!([{"kind": "next_event", "title": "Next up"},
            {"kind": "events_list", "title": "Upcoming"},
            {"kind": "events_list", "title": "Archive", "show": "past"}]),
        ),
        (
            "radio",
            json!([{"kind": "events_list", "event_kind": "radio"}]),
        ),
    ];
    for (slug, b) in blocks {
        let id = tree.create(None, Kind::Page, slug, "Dates").unwrap().id;
        revs.save(&id, b.as_array().unwrap(), "owner").unwrap();
        tree.publish(&id).unwrap();
    }
    let before = page(&r, "/dates").await;
    assert!(before.contains("No dates announced yet.") && before.contains("No past dates yet."));

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let now = now.as_millis() as i64;
    let soon = event(
        &r,
        &owner,
        "Warehouse Night",
        "gig",
        now + 7 * DAY,
        "announced",
    )
    .await;
    event(&r, &owner, "Off Night", "gig", now + 9 * DAY, "cancelled").await;
    event(&r, &owner, "Old Night", "gig", now - 30 * DAY, "announced").await;
    event(&r, &owner, "Secret Draft", "gig", now + 3 * DAY, "draft").await;
    event(
        &r,
        &owner,
        "Private Party",
        "private",
        now + 2 * DAY,
        "announced",
    )
    .await;
    event(
        &r,
        &owner,
        "Radio Hour",
        "radio",
        now + 14 * DAY,
        "announced",
    )
    .await;

    let html = page(&r, "/dates").await; // the cached empty page was evicted
    assert!(html.contains("<strong>Warehouse Night</strong>"), "{html}");
    assert!(html.contains("<s>Off Night</s>") && html.contains("li-event--cancelled"));
    assert!(
        html.contains(&format!("href=\"/p/events/{soon}.ics\"")),
        "{html}"
    );
    assert!(html.contains("\"@type\":\"MusicEvent\""), "{html}");
    let past = html.split("data-mode=\"past\"").nth(1).unwrap();
    assert!(
        past.contains("Old Night") && !past.contains("Warehouse Night"),
        "{past}"
    );
    let next = html.split("data-mode=\"next\"").nth(1).unwrap();
    let next = next.split("</section>").next().unwrap();
    assert!(
        next.contains("Warehouse Night") && !next.contains("Radio Hour"),
        "{next}"
    );
    for hidden in ["Secret Draft", "Private Party", "door code"] {
        assert!(!html.contains(hidden), "{hidden} leaked: {html}");
    }
    let radio = page(&r, "/radio").await;
    assert!(
        radio.contains("Radio Hour") && !radio.contains("Warehouse Night"),
        "{radio}"
    );
}
