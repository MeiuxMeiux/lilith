//! W1-30: people, roles and invites as the account panel calls them: users.view to
//! list, step-up + users.manage to change a role (owner rules hold), invites never
//! grant owner and need the role's perms.

use crate::rig;

use rig::{parse, rig};

#[tokio::test]
async fn list_roles_set_role_and_invite() {
    let r = rig();
    let o = r.owner();
    let e = r.editor(&o);
    assert_eq!(
        r.call("GET", "/admin/api/users", None, false, None).await.0,
        401
    );
    assert_eq!(
        r.call("GET", "/admin/api/users", Some(&e), false, None)
            .await
            .0,
        403,
        "editor lacks users.view"
    );
    let (code, _, body) = r
        .call("GET", "/admin/api/users", Some(&o), false, None)
        .await;
    assert_eq!(code, 200);
    let v = parse(&body);
    assert_eq!(
        (v["me"]["role"].as_str(), v["me"]["perms"][0].as_str()),
        (Some("owner"), Some("*"))
    );
    let role = |n: &str| {
        v["roles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["name"] == n)
            .cloned()
            .unwrap()
    };
    assert_eq!(
        role("editor")["perms"],
        serde_json::json!(["content.edit", "content.publish", "content.view"])
    );
    let users = v["users"].as_array().unwrap();
    assert_eq!(users.len(), 2);
    let role_of = |v: &serde_json::Value, id: &str| {
        let u = v["users"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["id"] == id)
            .cloned();
        u.unwrap()["role"].as_str().unwrap().to_string()
    };
    assert_eq!(role_of(&v, &e.user.to_string()), "editor");

    // role change: CSRF + step-up; unknown role 404; the last owner stays owner
    let url = format!("/admin/api/users/{}/role", e.user);
    let to_mod = Some("{\"role\":\"moderator\"}");
    let (code, res, _) = r.call("PUT", &url, Some(&o), true, to_mod).await;
    assert_eq!(code, 401);
    assert!(res.headers().get("www-authenticate").is_some());
    let up = r.step_up(&o);
    assert_eq!(
        r.call("PUT", &url, Some(&up), false, to_mod).await.0,
        403,
        "CSRF"
    );
    assert_eq!(r.call("PUT", &url, Some(&up), true, to_mod).await.0, 200);
    let bad = Some("{\"role\":\"wizard\"}");
    let (code, _, body) = r.call("PUT", &url, Some(&up), true, bad).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (404, Some("unknown_role"))
    );
    let me = format!("/admin/api/users/{}/role", o.user);
    let (code, _, body) = r.call("PUT", &me, Some(&up), true, to_mod).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (409, Some("last_owner"))
    );
    let (_, _, body) = r
        .call("GET", "/admin/api/users", Some(&up), false, None)
        .await;
    assert_eq!(role_of(&parse(&body), &e.user.to_string()), "moderator");

    // invites: token once, owner only from a live owner (OH-04), ttl bounds, and the role's perms are needed
    let inv = |b: &'static str| Some(b);
    let (code, _, body) = r
        .call(
            "POST",
            "/admin/api/invites",
            Some(&up),
            true,
            inv("{\"role\":\"editor\",\"ttl_ms\":3600000}"),
        )
        .await;
    assert_eq!(code, 200);
    assert!(parse(&body)["token"]
        .as_str()
        .is_some_and(|t| !t.is_empty()));
    let (code, _, body) = r
        .call(
            "POST",
            "/admin/api/invites",
            Some(&up),
            true,
            inv("{\"role\":\"owner\",\"ttl_ms\":3600000}"),
        )
        .await;
    assert_eq!(
        code, 200,
        "a stepped-up owner may invite a co-owner: {body}"
    );
    let (code, _, body) = r
        .call(
            "POST",
            "/admin/api/invites",
            Some(&up),
            true,
            inv("{\"role\":\"editor\",\"ttl_ms\":5}"),
        )
        .await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (400, Some("bad_ttl"))
    );
    let (code, _, _) = r
        .call(
            "POST",
            "/admin/api/invites",
            Some(&e),
            true,
            inv("{\"role\":\"member\",\"ttl_ms\":3600000}"),
        )
        .await;
    assert_eq!(code, 403, "a moderator cannot invite");
}
