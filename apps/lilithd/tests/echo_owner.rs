//! Echo share revoke in the real app: an editor (echo.share) may not revoke someone
//! else's link (404, link still live); the creator may; the owner (echo.share.manage via
//! `*`) may revoke anyone's. Each create and revoke appends one audit-chain row.

use crate::rig;

use rig::{parse, rig, Rig, Who};

fn audit_rows(r: &Rig, action: &str) -> i64 {
    let q = "SELECT COUNT(*) FROM audit_log WHERE action = ?1";
    let st = &r.booted.state.store;
    st.read(|c| Ok(c.one::<(i64,)>(q, [action])?.0)).unwrap()
}

async fn mint(r: &Rig, w: &Who) -> (String, String) {
    let body = Some(r#"{"target":"/notes/first"}"#);
    let (code, _, t) = r.call("POST", "/p/echo/shares", Some(w), true, body).await;
    assert_eq!(code, 201, "{t}");
    let v = parse(&t);
    let s = |k: &str| v[k].as_str().unwrap().to_string();
    (s("id"), s("token"))
}

#[tokio::test]
async fn share_revoke_is_owner_scoped_and_audited() {
    let r = rig();
    r.booted.state.plugins.enable("echo").unwrap();
    let owner = r.owner();
    let editor = r.editor(&owner);

    let (id, tok) = mint(&r, &owner).await;
    let del = format!("/p/echo/shares/{id}");
    let (code, _, t) = r.call("DELETE", &del, Some(&editor), true, None).await;
    assert_eq!(code, 404, "not the editor's link: {t}");
    let link = format!("/p/echo/s/{tok}");
    assert_eq!(r.call("GET", &link, None, false, None).await.0, 303);
    assert_eq!(audit_rows(&r, "echo.share.revoke"), 0);

    let (code, _, _) = r.call("DELETE", &del, Some(&owner), true, None).await;
    assert_eq!(code, 204, "creator revokes");

    let (id, tok) = mint(&r, &editor).await;
    let del = format!("/p/echo/shares/{id}");
    let (code, _, _) = r.call("DELETE", &del, Some(&owner), true, None).await;
    assert_eq!(code, 204, "echo.share.manage revokes anyone's");
    let link = format!("/p/echo/s/{tok}");
    assert_eq!(r.call("GET", &link, None, false, None).await.0, 404);

    assert_eq!(audit_rows(&r, "echo.share.create"), 2);
    assert_eq!(audit_rows(&r, "echo.share.revoke"), 2);
}
