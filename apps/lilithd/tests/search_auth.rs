//! W4-10 gates on the admin search routes: signed out 401; POST rebuild without CSRF 403;
//! a moderator (no `settings.edit`) cannot rebuild; a member searches published content
//! only (403 on `kinds=comments`); a moderator gets both kinds; a rebuild is one
//! `search.rebuild` audit row.
#![cfg(feature = "community")]

use crate::rig;

use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use rig::{parse, rig};
use serde_json::json;

#[tokio::test]
async fn search_routes_are_gated_live_and_audited() {
    let r = rig();
    let owner = r.owner();
    let store = r.booted.state.store.clone();
    for id in ["content", "community"] {
        r.booted.state.plugins.enable(id).unwrap();
    }
    let user = |name: &str, role: &str| {
        r.who(
            rbac::in_tx(&store, |k| {
                rbac::create_user(k, &ChainHook, owner.user, name, role)
            })
            .unwrap(),
        )
    };
    let (mo, member) = (
        user("Nocturne Mod", "moderator"),
        user("Nocturne Reader", "member"),
    );
    let (q, rb) = ("/admin/api/search?q=lantern", "/admin/api/search/rebuild");

    assert_eq!(r.call("GET", q, None, false, None).await.0, 401);
    assert_eq!(r.call("POST", rb, None, true, None).await.0, 401);
    assert_eq!(r.call("POST", rb, Some(&owner), false, None).await.0, 403);
    assert_eq!(r.call("POST", rb, Some(&mo), true, None).await.0, 403);
    let mq = format!("{q}&kinds=comments");
    assert_eq!(r.call("GET", &mq, Some(&member), false, None).await.0, 403);
    let (code, _, text) = r.call("GET", q, Some(&member), false, None).await;
    assert_eq!(code, 200, "{text}");
    assert_eq!(
        parse(&text)["kinds"],
        json!(["content"]),
        "no comments kind"
    );

    let (code, _, text) = r.call("GET", q, Some(&mo), false, None).await;
    assert_eq!(code, 200, "{text}");
    assert_eq!(parse(&text)["kinds"], json!(["content", "comments"]));

    let audits = || {
        let sql = "SELECT COUNT(*) FROM audit_log WHERE action = 'search.rebuild'";
        store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
    };
    assert_eq!(audits(), 0);
    let (code, _, text) = r.call("POST", rb, Some(&owner), true, None).await;
    assert_eq!(code, 200, "{text}");
    let kinds: Vec<_> = parse(&text)["rebuilt"].as_array().unwrap().to_vec();
    assert_eq!(kinds.len(), 2, "{text}");
    assert_eq!(audits(), 1);
}
