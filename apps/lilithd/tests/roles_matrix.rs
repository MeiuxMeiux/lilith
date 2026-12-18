//! W3-05c: the role matrix API. roles.manage reads the matrix; copy, grant and revoke
//! need CSRF and a fresh step-up, go through the rbac fns and never touch a built-in.

use crate::rig;

use rig::{parse, rig, Rig, Who};
use serde_json::Value;

const M: &str = "/admin/api/roles";

async fn matrix(r: &Rig, w: &Who) -> Value {
    let (code, _, body) = r.call("GET", M, Some(w), false, None).await;
    assert_eq!(code, 200, "{body}");
    parse(&body)
}

fn perms_of(v: &Value, role: &str) -> Vec<String> {
    let r = v["roles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == role);
    let r = r.unwrap_or_else(|| panic!("no role {role}: {v}"));
    let p = r["perms"].as_array().unwrap().iter();
    p.map(|p| p.as_str().unwrap().to_string()).collect()
}

fn builtin(v: &Value, role: &str) -> bool {
    let r = v["roles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == role);
    r.unwrap()["builtin"].as_bool().unwrap()
}

async fn copy(r: &Rig, w: &Who, from: &str, name: &str) -> (u16, Value) {
    let b = format!("{{\"from\":\"{from}\",\"name\":\"{name}\"}}");
    let (code, _, body) = r.call("POST", M, Some(w), true, Some(&b)).await;
    (code, parse(&body))
}

#[tokio::test]
async fn matrix_lists_registered_perms_and_builtin_roles() {
    let r = rig();
    let o = r.owner();
    let v = matrix(&r, &o).await;
    let all: Vec<String> = serde_json::from_value(v["perms"].clone()).unwrap();
    assert!(all.iter().any(|p| p == "roles.manage") && !all.iter().any(|p| p == "*"));
    assert_eq!(perms_of(&v, "owner"), all, "owner's * shows as every perm");
    for b in ["owner", "admin", "editor", "moderator", "support", "member"] {
        assert!(builtin(&v, b), "{b}");
    }
    assert_eq!(
        perms_of(&v, "editor"),
        ["content.edit", "content.publish", "content.view"]
    );
}

#[tokio::test]
async fn copy_then_toggle_a_custom_role() {
    let r = rig();
    let up = r.step_up(&r.owner());
    assert_eq!(copy(&r, &up, "editor", "writer").await.0, 201);
    let v = matrix(&r, &up).await;
    assert!(!builtin(&v, "writer"));
    assert_eq!(perms_of(&v, "writer"), perms_of(&v, "editor"));

    let url = format!("{M}/writer/perms/support.view");
    let (code, _, body) = r.call("PUT", &url, Some(&up), true, None).await;
    assert_eq!(code, 200, "{body}");
    assert!(perms_of(&matrix(&r, &up).await, "writer").contains(&"support.view".into()));
    let (code, _, _) = r.call("DELETE", &url, Some(&up), true, None).await;
    assert_eq!(code, 200);
    let url = format!("{M}/writer/perms/content.publish");
    assert_eq!(r.call("DELETE", &url, Some(&up), true, None).await.0, 200);
    let v = matrix(&r, &up).await;
    assert_eq!(perms_of(&v, "writer"), ["content.edit", "content.view"]);
    assert_eq!(perms_of(&v, "editor").len(), 3, "the preset is untouched");

    // an owner copy expands * to concrete perms; names are checked
    assert_eq!(copy(&r, &up, "owner", "deputy").await.0, 201);
    let v = matrix(&r, &up).await;
    assert_eq!(perms_of(&v, "deputy"), perms_of(&v, "owner"));
    let (code, e) = copy(&r, &up, "editor", "writer").await;
    assert_eq!((code, e["error"].as_str()), (409, Some("role_exists")));
    let (code, e) = copy(&r, &up, "wizard", "mage").await;
    assert_eq!((code, e["error"].as_str()), (404, Some("unknown_role")));
    let (code, e) = copy(&r, &up, "editor", "Bad Name").await;
    assert_eq!((code, e["error"].as_str()), (400, Some("invalid")));
}

#[tokio::test]
async fn builtin_roles_are_409() {
    let r = rig();
    let up = r.step_up(&r.owner());
    for m in ["PUT", "DELETE"] {
        let url = format!("{M}/editor/perms/content.view");
        let (code, _, body) = r.call(m, &url, Some(&up), true, None).await;
        assert_eq!(
            (code, parse(&body)["error"].as_str()),
            (409, Some("builtin_role"))
        );
    }
    let (code, e) = copy(&r, &up, "member", "admin").await;
    assert_eq!((code, e["error"].as_str()), (409, Some("builtin_role")));
    assert_eq!(perms_of(&matrix(&r, &up).await, "editor").len(), 3);
}

#[tokio::test]
async fn writes_need_csrf_and_step_up() {
    let r = rig();
    let o = r.owner();
    let b = Some("{\"from\":\"editor\",\"name\":\"writer\"}");
    let (code, _, body) = r.call("POST", M, Some(&o), true, b).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (401, Some("step_up_required"))
    );
    let up = r.step_up(&o);
    assert_eq!(r.call("POST", M, Some(&up), false, b).await.0, 403, "CSRF");
    assert_eq!(r.call("POST", M, Some(&up), true, b).await.0, 201);
    let url = format!("{M}/writer/perms/support.view");
    assert_eq!(r.call("PUT", &url, Some(&up), false, None).await.0, 403);
    assert_eq!(r.call("PUT", &url, Some(&o), true, None).await.0, 401);
    assert_eq!(
        r.call("DELETE", M, Some(&up), true, None).await.0,
        405,
        "no drop"
    );
}

#[tokio::test]
async fn editor_is_403() {
    let r = rig();
    let o = r.owner();
    let e = r.editor(&o);
    let (code, _, body) = r.call("GET", M, Some(&e), false, None).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (403, Some("forbidden"))
    );
    let up = r.step_up(&e);
    assert_eq!(copy(&r, &up, "editor", "writer").await.0, 403);
    let url = format!("{M}/member/perms/content.view");
    assert_eq!(r.call("PUT", &url, Some(&up), true, None).await.0, 403);
    assert_eq!(r.call("GET", M, None, false, None).await.0, 401);
}
