//! W4-05d IndexNow on publish: content's (and desk's) Tree feeds the booted IndexQueue.
//! Off (default) = zero egress calls; on = one batched ping per window for N publishes
//! (explicit flush here, no sleeps); a failed ping is logged and dropped, the publish
//! stands; the desk publish path pings too; two booted servers never share a queue.
#![cfg(feature = "desk")]

use crate::rig;

use lilith_egress::replay::save;
use lilith_egress::Response;
use lilith_plugin_content::Kind;
use lilith_plugin_desk::{Action, Edit, Kind as Story};
use lilithd::site::indexnow::{Ping, ENDPOINT};
use lilithd::wire::{content, desk};
use serde_json::{json, Value};

fn booted(domain: bool) -> rig::Rig {
    let dir = tempfile::tempdir().unwrap();
    let extra = if domain {
        "domain = \"nocturne.example\"\n"
    } else {
        ""
    };
    let toml = format!("{}{extra}", rig::TOML);
    std::fs::write(dir.path().join("lilith.toml"), toml).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    std::fs::write(dir.path().join("dist/li-admin-shell.js"), rig::SHELL_JS).unwrap();
    let r = rig::reboot(dir);
    r.booted.state.plugins.enable("content").unwrap();
    r
}

fn indexnow_on(r: &rig::Rig) {
    let q = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
             SELECT 'site', COALESCE(MAX(rev), 0) + 1, ?1, 0, 'nocturne-test'
             FROM plugin_settings_revs WHERE plugin = 'site'";
    let store = &r.booted.state.store;
    let on = r#"{"indexnow":true}"#;
    store.write(|c| c.execute(q, [on]).map(|_| ())).unwrap();
}

fn recorded(r: &rig::Rig) {
    let dir = r.dir.path().join("fixtures");
    std::fs::create_dir_all(&dir).unwrap();
    let res = Response {
        status: 202,
        url: ENDPOINT.into(),
        headers: vec![("content-type".into(), "text/plain".into())],
        body: Vec::new(),
    };
    save(&dir, "POST", &res).unwrap();
}

/// Create and publish root pages through the observed Tree.
fn publish(r: &rig::Rig, slugs: &[&str]) {
    let tree = content::tree(&r.booted.state.store, &r.booted.index);
    for s in slugs {
        let n = tree.create(None, Kind::Page, s, s).unwrap();
        tree.publish(&n.id).unwrap();
    }
}

#[tokio::test]
async fn off_by_default_makes_zero_egress_calls() {
    let r = booted(true); // no fixture either: any call would fail and count
    publish(&r, &["pricing", "about"]);
    assert_eq!(r.booted.index.flush().await, None, "nothing queued");
    assert_eq!(r.booted.index.pings(), 0);
    let r = booted(false); // on, but no domain: the site never attached egress
    indexnow_on(&r);
    publish(&r, &["pricing"]);
    assert_eq!(r.booted.index.flush().await, None, "inert queue, no buffer");
    assert_eq!(r.booted.index.pings(), 0);
}

#[tokio::test]
async fn on_sends_one_batched_ping_for_many_publishes() {
    let r = booted(true);
    indexnow_on(&r);
    recorded(&r);
    publish(&r, &["pricing", "about", "faq"]);
    let q = &r.booted.index;
    assert_eq!(q.flush().await, Some(Ok(Ping::Sent(202))));
    assert_eq!(q.pings(), 1, "three publishes, one ping");
    assert_eq!(q.flush().await, None, "the batch is gone");
}

#[tokio::test]
async fn a_failed_ping_is_dropped_and_the_publish_stands() {
    let r = booted(true);
    indexnow_on(&r); // no fixture: egress refuses the call
    publish(&r, &["pricing"]);
    let q = &r.booted.index;
    assert!(matches!(q.flush().await, Some(Err(_))));
    assert_eq!((q.pings(), q.flush().await), (1, None), "no retry loop");
    let (code, _, body) = r.call("GET", "/pricing", None, false, None).await;
    assert_eq!(code, 200, "published page serves: {body}");
}

fn body() -> Value {
    let w = [
        "night", "quiet", "lamp", "river", "stone", "harbor", "violet", "orbit",
    ];
    let words: Vec<&str> = (0..320).map(|i| w[(i * 7 + i / 8) % w.len()]).collect();
    let blocks: Vec<Value> = words
        .chunks(40)
        .map(|c| json!({ "kind": "rich_text", "spans": [{ "text": c.join(" ") }] }))
        .collect();
    Value::Array(blocks)
}

#[tokio::test]
async fn desk_publish_pings_too() {
    let r = booted(true);
    r.booted.state.plugins.enable("desk").unwrap();
    indexnow_on(&r);
    recorded(&r);
    let me = r.owner().user.to_string();
    let d = desk::desk(&r.booted.state.store, &r.booted.index);
    let s = d.pitch(&me, Story::Feature, "Nocturne at night").unwrap();
    for a in [Action::Accept, Action::Start] {
        d.act(&me, &s.id, a, "").unwrap();
    }
    let e = Edit {
        headline: None,
        byline: Some("Nocturne Desk".into()),
        splash: Some("splash/night.png".into()),
        body: Some(body()),
    };
    d.edit(&me, &s.id, &e).unwrap();
    d.act(&me, &s.id, Action::Submit, "").unwrap();
    let s = d.act(&me, &s.id, Action::Publish, "ship").unwrap();
    assert!(s.node_id.is_some());
    assert_eq!(r.booted.index.flush().await, Some(Ok(Ping::Sent(202))));
    assert_eq!(r.booted.index.pings(), 1);
}

#[tokio::test]
async fn two_servers_never_share_a_queue() {
    let (a, b) = (booted(true), booted(true));
    indexnow_on(&a);
    indexnow_on(&b);
    recorded(&a);
    publish(&a, &["pricing"]);
    assert_eq!(b.booted.index.flush().await, None, "b saw nothing");
    assert_eq!(a.booted.index.flush().await, Some(Ok(Ping::Sent(202))));
    assert_eq!((a.booted.index.pings(), b.booted.index.pings()), (1, 0));
}
