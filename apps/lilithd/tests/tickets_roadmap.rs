//! DS-49 idea -> roadmap: staff files an idea once as a private roadmap request; the
//! detail shows the link with live votes; bugs are refused; roadmap off = 404.
#![cfg(all(feature = "tickets", feature = "roadmap"))]

use crate::rig;
use crate::tickets_kit;

use serde_json::Value;
use tickets_kit::{anon, id_of, report, rig, user};

async fn post(r: &rig::Rig, who: &rig::Who, id: &str, csrf: bool) -> (u16, Value) {
    let url = format!("/admin/api/tickets/{id}/roadmap");
    let (code, _, text) = r.call("POST", &url, Some(who), csrf, None).await;
    (code, serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn filed(r: &rig::Rig, who: &rig::Who, kind: &str) -> String {
    let (code, v) = anon(r, report(kind)).await;
    assert_eq!(code, 201, "{v}");
    id_of(r, who, &v["number"]).await
}

#[tokio::test]
async fn idea_links_once_with_votes() {
    let (r, owner) = rig();
    r.booted.state.plugins.enable("roadmap").unwrap();
    let idea = filed(&r, &owner, "idea").await;
    let url = format!("/admin/api/tickets/{idea}");
    let (_, _, text) = r.call("GET", &url, Some(&owner), false, None).await;
    assert!(serde_json::from_str::<Value>(&text).unwrap()["roadmap"].is_null());

    assert_ne!(post(&r, &owner, &idea, false).await.0, 200, "csrf required");
    let member = user(&r, &owner, "member");
    assert_eq!(post(&r, &member, &idea, true).await.0, 403);

    let (code, v) = post(&r, &owner, &idea, true).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(
        (v["created"].as_bool(), v["public"].as_bool()),
        (Some(true), Some(false))
    );
    assert_eq!(
        (v["status"].as_str(), v["votes"].as_i64()),
        (Some("later"), Some(0))
    );
    let (code, again) = post(&r, &owner, &idea, true).await;
    assert_eq!(
        (code, again["item"].clone(), again["created"].as_bool()),
        (200, v["item"].clone(), Some(false))
    );

    let (_, _, text) = r.call("GET", &url, Some(&owner), false, None).await;
    let d: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(d["roadmap"]["item"], v["item"]);
    assert_eq!(d["roadmap"]["votes"].as_i64(), Some(0));

    let bug = filed(&r, &owner, "bug").await;
    let (code, v) = post(&r, &owner, &bug, true).await;
    assert_eq!((code, v["error"].as_str()), (409, Some("not_idea")));
}

#[tokio::test]
async fn roadmap_off_is_404() {
    let (r, owner) = rig();
    let _ = r.booted.state.plugins.disable("roadmap");
    let idea = filed(&r, &owner, "idea").await;
    let (code, v) = post(&r, &owner, &idea, true).await;
    assert_eq!(
        (code, v["error"].as_str()),
        (404, Some("roadmap_off")),
        "{v}"
    );
}
