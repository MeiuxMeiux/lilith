//! W4-04: the community plugin mounts at /p/community behind the kernel gate. Enabled,
//! the tree and vote routes serve (session, CSRF, live `community.vote`); disabled,
//! they are inert 404s and no row is touched; re-enabled, the same data is back.
#![cfg(feature = "community")]

use crate::rig;

use std::sync::Arc;

use lilith_auth::rbac;
use lilith_plugin_community::{Comments, Mode, NewComment, Votes};
use lilith_plugin_content::{Kind, Tree};
use lilithd::audit::ChainHook;
use lilithd::wire::community::ports;
use rig::{parse, rig, Rig};
use serde_json::json;

fn rows(r: &Rig) -> (i64, i64) {
    let q1 = "SELECT COUNT(*) FROM community_comments";
    let q2 = "SELECT COUNT(*) FROM community_votes";
    let st = &r.booted.state.store;
    st.read(|c| Ok((c.one::<(i64,)>(q1, [])?.0, c.one::<(i64,)>(q2, [])?.0)))
        .unwrap()
}

fn set(r: &Rig, id: &str, on: bool) {
    let p = &r.booted.state.plugins;
    match on {
        true => p.enable(id).unwrap(),
        false => p.disable(id).unwrap(),
    }
}

#[tokio::test]
async fn enabled_serves_disabled_is_inert_and_reenable_keeps_data() {
    let r = rig();
    let owner = r.owner();
    let store = r.booted.state.store.clone();
    let tree = |n: &str| format!("/p/community/c/{n}");
    assert_eq!(r.call("GET", &tree("x"), None, false, None).await.0, 404);
    set(&r, "content", true);
    set(&r, "community", true);

    // Fixture: a Nocturne page with comments and up/down votes on, one member comment.
    let page = Tree::new(store.clone(), Arc::new(|| 1_700_000_000_000))
        .create(None, Kind::Page, "nocturne-notes", "Notes")
        .unwrap();
    let mut p = ports(&store);
    p.bot_check = Arc::new(|_: &str| true);
    let c = Comments::new(store.clone(), p);
    c.set_comments(&page.id, true).unwrap();
    Votes::new(c.clone())
        .set_vote_mode(&page.id, Mode::UpDown)
        .unwrap();
    let author = rbac::in_tx(&store, |k| {
        rbac::create_user(k, &ChainHook, owner.user, "Nocturne Reader", "member")
    })
    .unwrap();
    let body = json!([{ "text": "first light" }]);
    let n = NewComment {
        node: page.id.clone(),
        parent: None,
        author: author.to_string(),
        body,
        proof: "ok".into(),
    };
    let id = c.post(&n).unwrap();

    let url = tree(&page.id);
    let (code, _, text) = r.call("GET", &url, None, false, None).await;
    assert_eq!(code, 200, "{text}");
    assert_eq!(parse(&text)["comments"][0]["id"], json!(id));
    let vote = format!("{url}/vote");
    let up = json!({ "target": "comment", "id": id, "value": 1 }).to_string();
    let call = |w, csrf| r.call("POST", &vote, w, csrf, Some(&up));
    assert_eq!(call(None, false).await.0, 401, "no session");
    assert_eq!(call(Some(&owner), false).await.0, 403, "no CSRF");
    let (code, _, text) = call(Some(&owner), true).await;
    assert_eq!(
        (code, parse(&text)["up"].clone()),
        (200, json!(1)),
        "{text}"
    );
    let me = r.who(author);
    let (code, _, _) = r.call("POST", &vote, Some(&me), true, Some(&up)).await;
    assert_eq!(code, 400, "no self-votes");
    let before = rows(&r);

    set(&r, "community", false);
    assert_eq!(r.call("GET", &url, None, false, None).await.0, 404);
    assert_eq!(call(Some(&owner), true).await.0, 404, "inert");
    assert_eq!(rows(&r), before, "disable never deletes");

    set(&r, "community", true);
    let (code, _, text) = r.call("GET", &url, None, false, None).await;
    assert_eq!(code, 200);
    let v = parse(&text);
    assert_eq!(
        (
            v["comments"][0]["id"].clone(),
            v["comments"][0]["up"].clone()
        ),
        (json!(id), json!(1))
    );
    assert_eq!(rows(&r), before, "same data");
}
