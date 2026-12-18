//! W4-10 end to end: GET /admin/api/search merges content and comment hits ranked by
//! score; a hidden comment never appears; a post or edit after the last rebuild is found
//! (catch-up); FTS5 syntax in `q` never errors; a row slipped in with an old stamp is
//! found on the next query (W4-03f change-log watermark), and POST
//! /admin/api/search/rebuild still fills a new table and keeps the old one.
#![cfg(feature = "community")]

use crate::rig;

use std::sync::Arc;

use lilith_auth::rbac;
use lilith_plugin_community::{Comments, NewComment};
use lilith_plugin_content::Kind;
use lilithd::audit::ChainHook;
use lilithd::wire::{community::ports, content};
use rig::{parse, rig, Rig, Who};
use serde_json::{json, Value};

async fn search(r: &Rig, w: &Who, q: &str) -> Value {
    let url = format!("/admin/api/search?q={}", urlencode(q));
    let (code, _, text) = r.call("GET", &url, Some(w), false, None).await;
    assert_eq!(code, 200, "{q}: {text}");
    parse(&text)
}

fn urlencode(q: &str) -> String {
    form_urlencoded::byte_serialize(q.as_bytes()).collect()
}

fn ids(v: &Value, kind: &str) -> Vec<String> {
    let hits = v["hits"].as_array().unwrap();
    let k = hits.iter().filter(|h| h["kind"] == kind);
    k.map(|h| h["id"].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn merged_ranked_hidden_filtered_injection_safe_and_rebuilt() {
    let r = rig();
    let owner = r.owner();
    let store = r.booted.state.store.clone();
    for id in ["content", "community"] {
        r.booted.state.plugins.enable(id).unwrap();
    }
    let user = |name: &str, role: &str| {
        rbac::in_tx(&store, |k| {
            rbac::create_user(k, &ChainHook, owner.user, name, role)
        })
        .unwrap()
    };
    let mo = r.who(user("Nocturne Mod", "moderator"));
    let tree = content::tree(&store, &r.booted.index);
    let page = tree.create(None, Kind::Page, "lantern", "Lantern").unwrap();
    tree.publish(&page.id).unwrap();

    let mut p = ports(&store);
    p.bot_check = Arc::new(|_: &str| true);
    let c = Comments::new(store.clone(), p);
    c.set_comments(&page.id, true).unwrap();
    let post = |author: &str, text: &str| {
        let a = user(author, "member").to_string();
        let n = NewComment {
            node: page.id.clone(),
            parent: None,
            author: a.clone(),
            body: json!([{ "text": text }]),
            proof: "ok".into(),
        };
        (c.post(&n).unwrap(), a)
    };
    let (kept, _) = post("Nocturne Reader", "the lantern glows over the lantern path");
    let (gone, _) = post("Nocturne Fan", "buy lantern gold now");
    let hide = format!("/p/community/mod/comments/{gone}/hide");
    let why = json!({ "reason": "advert" }).to_string();
    let (code, _, text) = r.call("POST", &hide, Some(&mo), true, Some(&why)).await;
    assert_eq!(code, 204, "{text}");

    let rb = "/admin/api/search/rebuild";
    let (code, _, text) = r.call("POST", rb, Some(&owner), true, None).await;
    assert_eq!(code, 200, "{text}");
    let v = search(&r, &owner, "lantern").await;
    assert_eq!(ids(&v, "content"), vec![page.id.clone()], "{v}");
    assert_eq!(
        ids(&v, "comments"),
        vec![kept.clone()],
        "hidden excluded: {v}"
    );
    let hits = v["hits"].as_array().unwrap();
    let scores: Vec<f64> = hits.iter().map(|h| h["score"].as_f64().unwrap()).collect();
    assert!(
        scores.windows(2).all(|w| w[0] >= w[1]),
        "ranked: {scores:?}"
    );
    let hit = &v["hits"].as_array().unwrap()[0];
    assert!(
        !hit["snippet"].as_str().unwrap().contains('<'),
        "plain text: {hit}"
    );

    // Fed on post and edit, without a rebuild.
    let (fresh, _) = post("Nocturne Guest", "a moth found the ember");
    assert_eq!(
        ids(&search(&r, &owner, "ember").await, "comments"),
        vec![fresh]
    );
    let (late, author) = post("Nocturne Late", "nothing to see");
    c.edit(&late, &author, &json!([{ "text": "now a cinder" }]))
        .unwrap();
    assert_eq!(
        ids(&search(&r, &owner, "cinder").await, "comments"),
        vec![late]
    );

    for q in [
        "\"*NEAR(", "title:x", "a OR", "(", "\"", "NOT", "*", "-x", "^a", "a:b:c", "",
    ] {
        search(&r, &owner, q).await;
    }
    let long = "x".repeat(201);
    let url = format!("/admin/api/search?q={long}");
    assert_eq!(r.call("GET", &url, Some(&owner), false, None).await.0, 422);

    // An old stamp behind everything indexed: the change log still carries it.
    let sneak = lilith_store::Ulid::new().to_string();
    let body = json!([{ "text": "quietwick" }]).to_string();
    let ins = "INSERT INTO community_comments (id, node_id, depth, author_id, body, created_at)
               VALUES (?1, ?2, 1, ?3, ?4, 1)";
    let row = lilith_store::params![sneak, page.id, owner.user.to_string(), body];
    store.write(|k| k.execute(ins, row)).unwrap();
    let wick = || async { ids(&search(&r, &owner, "quietwick").await, "comments") };
    assert_eq!(wick().await, vec![sneak.clone()], "no rebuild needed");
    let (code, _, text) = r.call("POST", rb, Some(&owner), true, None).await;
    assert_eq!(code, 200, "{text}");
    assert_eq!(wick().await, vec![sneak]);
    let t = "SELECT COUNT(*) FROM sqlite_master WHERE name GLOB 'community_fts_[12]'";
    let n = store.read(|k| k.one::<(i64,)>(t, [])).unwrap().0;
    assert_eq!(n, 2, "old table kept");
}
