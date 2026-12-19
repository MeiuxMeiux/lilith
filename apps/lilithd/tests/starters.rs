//! HEARTH-04 starters on the live app: each starter boots (a fresh instance, the owner
//! after a step-up applies it), `/` answers 200 with its home page, and the enabled plugin
//! list is exactly the card's. Applying is additive: a second starter keeps the first's
//! pages, plugins and skin. Refusals: no step-up, unknown id, a plugin this build lacks.
#![cfg(feature = "content")]

use std::collections::BTreeSet;

use serde_json::{json, Value};

use crate::rig::{parse, rig, Rig, Who};
use lilithd::plugins::starters::{all, get};

fn enabled(r: &Rig) -> BTreeSet<String> {
    let p = &r.booted.state.plugins;
    (p.ids().iter())
        .filter(|id| p.is_enabled(id).unwrap())
        .map(ToString::to_string)
        .collect()
}

/// POST the starter as `up` (an owner session after a step-up).
async fn apply(r: &Rig, up: &Who, id: &str) -> (u16, serde_json::Value) {
    let (c, _, t) = (r.call(
        "POST",
        &format!("/admin/api/starters/{id}"),
        Some(up),
        true,
        None,
    ))
    .await;
    (c, parse(&t))
}

#[test]
fn six_starters_parse_with_content_first_and_known_skins() {
    let ids: Vec<String> = all().unwrap().into_iter().map(|s| s.id).collect();
    let want = "website signups shop community bookings blank";
    assert_eq!(ids.join(" "), want);
    for s in all().unwrap() {
        assert_eq!(
            s.plugins.first().map(String::as_str),
            Some("content"),
            "{}",
            s.id
        );
        assert!(
            s.skin.as_deref().is_none_or(lilithd::skin::known),
            "{}",
            s.id
        );
        assert!(
            s.pages.iter().any(|p| p["slug"].as_str() == Some("home")),
            "{}",
            s.id
        );
    }
    assert!(get("nope").unwrap().is_none());
}

#[tokio::test]
async fn each_available_starter_boots_with_its_plugins_and_a_home_page() {
    for s in all().unwrap() {
        let r = rig();
        let before = enabled(&r);
        let (c, body) = apply(&r, &r.step_up(&r.owner()), &s.id).await;
        let gone = s.missing(|p| r.booted.state.plugins.manifest(p).is_some());
        if !gone.is_empty() {
            assert_eq!((c, body["missing"].clone()), (409, json!(gone)), "{}", s.id);
            assert_eq!(enabled(&r), before, "{}: nothing changed", s.id);
            continue;
        }
        assert_eq!(c, 200, "{}: {body}", s.id);
        let want: BTreeSet<String> = s.plugins.iter().cloned().collect();
        let added: BTreeSet<String> = enabled(&r).difference(&before).cloned().collect();
        let card_on: BTreeSet<String> = want.difference(&before).cloned().collect();
        assert_eq!(
            added, card_on,
            "{}: only the card's plugins switch on",
            s.id
        );
        assert!(want.is_subset(&enabled(&r)), "{}", s.id);
        assert_eq!(body["skin"].as_str(), s.skin.as_deref(), "{}", s.id);
        let (code, _, html) = r.call("GET", "/", None, false, None).await;
        let title = s.pages[0]["title"].as_str().unwrap();
        assert_eq!(code, 200, "{}: {html}", s.id);
        assert!(html.contains(title), "{}: home shows {title}", s.id);
    }
}

#[tokio::test]
async fn a_second_starter_only_adds() {
    let r = rig();
    let o = r.step_up(&r.owner());
    assert_eq!(apply(&r, &o, "website").await.0, 200);
    let (c, again) = apply(&r, &o, "website").await;
    assert_eq!(c, 200);
    assert_eq!(again["enabled"], json!([]), "{again}");
    assert_eq!(
        again["skipped"].as_array().unwrap().len(),
        2,
        "identical pages skipped"
    );
    let (c, shop) = apply(&r, &o, "shop").await;
    assert_eq!(c, 200, "{shop}");
    assert_eq!(shop["already"], json!(["content"]));
    assert_eq!(shop["skin"], Value::Null, "the first skin stays");
    assert_eq!(shop["kept"], json!(["home"]), "{shop}");
    for (path, text) in [
        ("/", "Welcome to Nocturne"),
        ("/about", "Our story"),
        ("/shipping", "The short version"),
    ] {
        let (code, _, html) = r.call("GET", path, None, false, None).await;
        assert_eq!(code, 200, "{path}");
        assert!(html.contains(text), "{path} keeps {text}");
    }
}

#[tokio::test]
async fn refusals_change_nothing() {
    let r = rig();
    let before = enabled(&r);
    let owner = r.owner();
    let (c, _, t) = r
        .call(
            "POST",
            "/admin/api/starters/website",
            Some(&owner),
            true,
            None,
        )
        .await;
    assert_eq!(
        (c, parse(&t)["error"].clone()),
        (401, "step_up_required".into())
    );
    let up = r.step_up(&owner);
    assert_eq!(apply(&r, &up, "nope").await.0, 404);
    let (c, _, t) = r
        .call("GET", "/admin/api/starters", Some(&up), false, None)
        .await;
    assert_eq!(c, 200);
    assert_eq!(parse(&t)["starters"].as_array().unwrap().len(), 6);
    assert_eq!(enabled(&r), before);
}
