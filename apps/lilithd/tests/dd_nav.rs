//! DD-25 red row: the product panels the shell bundles (runs, day of, reports, household,
//! waivers, readiness, my notifications) reach the owner's nav with their element and perm,
//! and the plugin-owned ones only while that plugin is enabled.
#![cfg(all(feature = "runs", feature = "household", feature = "waivers"))]

use crate::rig;

use rig::{parse, Rig, Who};

/// The nav panel `id` as (tag, perm), if listed for `who`.
async fn panel(r: &Rig, who: &Who, id: &str) -> Option<(String, String)> {
    let (code, _, body) = r
        .call("GET", "/admin/api/nav", Some(who), false, None)
        .await;
    assert_eq!(code, 200, "{body}");
    let v = parse(&body);
    let s = |p: &serde_json::Value, k: &str| p[k].as_str().unwrap_or("").to_string();
    let p = v["panels"].as_array()?.iter().find(|p| p["id"] == id)?;
    Some((s(p, "tag"), s(p, "perm")))
}

#[tokio::test]
async fn product_panels_list_while_their_plugin_is_on() {
    let r = rig::rig();
    let owner = r.owner();
    let owner = r.who(owner.user);
    let want = |t: &str, p: &str| Some((t.to_string(), p.to_string()));
    let rows = [
        ("runs", "runs", "li-admin-runs", "runs.manage"),
        ("dayof", "runs", "li-admin-dayof", "runs.manage"),
        ("reports", "runs", "li-admin-reports", "runs.manage"),
        (
            "household",
            "household",
            "li-admin-household",
            "household.view",
        ),
        ("waivers", "waivers", "li-admin-waivers", "waivers.manage"),
    ];
    let p = &r.booted.state.plugins;
    for (_, plugin, _, _) in rows {
        if p.is_enabled(plugin).unwrap() {
            p.disable(plugin).unwrap();
        }
    }
    for (id, ..) in rows {
        assert_eq!(panel(&r, &owner, id).await, None, "{id} listed while off");
    }
    let readiness = panel(&r, &owner, "readiness").await;
    assert_eq!(readiness, want("li-admin-readiness", "settings.edit"));
    for (_, plugin, _, _) in rows {
        if !p.is_enabled(plugin).unwrap() {
            p.enable(plugin).unwrap();
        }
    }
    for (id, _, tag, perm) in rows {
        assert_eq!(panel(&r, &owner, id).await, want(tag, perm), "{id}");
    }
}

/// DD-42: Trips carries the `runs:todo` badge and the runs route answers the owner.
#[tokio::test]
async fn trips_badge_names_the_runs_route() {
    let r = rig::rig();
    let owner = r.owner();
    let owner = r.who(owner.user);
    if !r.booted.state.plugins.is_enabled("runs").unwrap() {
        r.booted.state.plugins.enable("runs").unwrap();
    }
    let (_, _, body) = r
        .call("GET", "/admin/api/nav", Some(&owner), false, None)
        .await;
    let v = parse(&body);
    let trips = v["panels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "runs");
    assert_eq!(trips.unwrap()["badge"], "runs:todo");
    let (code, _, body) = r
        .call("GET", "/p/runs/admin/badge/todo", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(parse(&body)["count"], 0);
}
