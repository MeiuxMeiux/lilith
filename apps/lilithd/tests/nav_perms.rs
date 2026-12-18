//! H14-02 follow-up: the nav document carries the signed-in user's live perms and an
//! opaque user id, and built-in panels name the perm their routes check. W3-05a: a
//! user with no space gets 403 no_spaces instead of an empty shell.

use crate::rig;

use rig::{parse, rig};

#[tokio::test]
async fn nav_carries_live_perms_user_and_builtin_perms() {
    let r = rig();
    let o = r.owner();
    let (code, _, body) = r.call("GET", "/admin/api/nav", Some(&o), false, None).await;
    assert_eq!(code, 200);
    let v = parse(&body);
    assert_eq!(v["perms"], serde_json::json!(["*"]));
    assert_eq!(v["user"], o.user.to_string());
    let perm = |id: &str| {
        let p = v["panels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap();
        p["perm"].as_str().map(str::to_owned)
    };
    assert_eq!(perm("plugins").as_deref(), Some("plugins.manage"));
    assert_eq!(perm("keys").as_deref(), Some("settings.edit"));
    assert_eq!(perm("seasons").as_deref(), Some("settings.edit"), "W6-07e");
    assert_eq!(
        perm("account"),
        None,
        "every signed-in user manages their own account"
    );

    let e = r.editor(&o);
    let (code, _, body) = r.call("GET", "/admin/api/nav", Some(&e), false, None).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (403, Some("no_spaces")),
        "W3-05a: an editor with no content plugin enabled has no admin space"
    );
}
