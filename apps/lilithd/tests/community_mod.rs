//! W4-04d end to end: lilithd wires moderation, so a real moderator gets 200 on
//! /p/community/mod/queue (not a 500); a member is 403, signed out 401. A member flag
//! and a moderator hide go through the live gate (CSRF, `community.moderate` read from
//! RBAC) and land on the kernel audit chain; PUT mod/rules needs `community.rules`.
#![cfg(feature = "community")]

use crate::rig;

use std::sync::Arc;

use lilith_auth::rbac;
use lilith_plugin_community::{Comments, NewComment};
use lilith_plugin_content::{Kind, Tree};
use lilithd::audit::ChainHook;
use lilithd::wire::community::ports;
use rig::{parse, rig};
use serde_json::json;

#[tokio::test]
async fn real_moderator_reads_the_queue_and_acts_audited() {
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
    let (author, flagger) = (
        user("Nocturne Reader", "member"),
        user("Nocturne Fan", "member"),
    );
    let (mo, admin) = (
        user("Nocturne Mod", "moderator"),
        user("Nocturne Admin", "admin"),
    );
    let page = Tree::new(store.clone(), Arc::new(|| 1_700_000_000_000))
        .create(None, Kind::Page, "nocturne-mod", "Mod")
        .unwrap();
    let mut p = ports(&store);
    p.bot_check = Arc::new(|_: &str| true);
    let c = Comments::new(store.clone(), p);
    c.set_comments(&page.id, true).unwrap();
    let n = NewComment {
        node: page.id.clone(),
        parent: None,
        author: author.to_string(),
        body: json!([{ "text": "buy Nocturne gold" }]),
        proof: "ok".into(),
    };
    let id = c.post(&n).unwrap();

    let q = "/p/community/mod/queue";
    let (mw, fw, aw) = (r.who(mo), r.who(flagger), r.who(admin));
    assert_eq!(r.call("GET", q, None, false, None).await.0, 401);
    assert_eq!(r.call("GET", q, Some(&fw), false, None).await.0, 403);
    let flag = json!({ "comment": id, "reason": "spam", "note": "" }).to_string();
    let furl = format!("/p/community/c/{}/flag", page.id);
    let (code, _, text) = r.call("POST", &furl, Some(&fw), true, Some(&flag)).await;
    assert_eq!(code, 204, "{text}");
    let (code, head, text) = r.call("GET", q, Some(&mw), false, None).await;
    assert_eq!(code, 200, "wired, not a 500: {text}");
    assert_eq!(head.headers()["cache-control"], "no-store");
    assert_eq!(parse(&text)["items"][0]["comment"], json!(id));
    assert_eq!(parse(&text)["items"][0]["reasons"], json!(["spam"]));

    let audits = || {
        let sql = "SELECT COUNT(*) FROM audit_log WHERE action LIKE 'community.%'";
        store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
    };
    let hide = format!("/p/community/mod/comments/{id}/hide");
    let why = json!({ "reason": "advert" }).to_string();
    assert_eq!(
        r.call("POST", &hide, Some(&mw), false, Some(&why)).await.0,
        403
    );
    assert_eq!(
        r.call("POST", &hide, Some(&fw), true, Some(&why)).await.0,
        403
    );
    assert_eq!(audits(), 0);
    let (code, _, text) = r.call("POST", &hide, Some(&mw), true, Some(&why)).await;
    assert_eq!(code, 204, "{text}");
    assert_eq!(audits(), 1, "one audit row");
    let kept = "SELECT COUNT(*) FROM community_comments WHERE hidden_at IS NOT NULL";
    assert_eq!(store.read(|c| c.one::<(i64,)>(kept, [])).unwrap().0, 1);

    let rules = "/p/community/mod/rules";
    let set = json!({ "new_days": 0, "links": true, "max_mentions": 5 }).to_string();
    assert_eq!(
        r.call("PUT", rules, Some(&mw), true, Some(&set)).await.0,
        403
    );
    assert_eq!(
        r.call("PUT", rules, Some(&aw), true, Some(&set)).await.0,
        204
    );
    let (code, _, text) = r.call("GET", rules, Some(&mw), false, None).await;
    assert_eq!((code, parse(&text)["new_days"].clone()), (200, json!(0)));
}
