//! OH-40: removing a helper over HTTP. `DELETE /admin/api/users/{id}` needs users.manage,
//! CSRF and a fresh step-up; owners leave only by the 24 h notice (409), nobody removes
//! themselves (409), and a removed helper's session stops working at once.

use crate::rig;

use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use rig::{parse, rig};

fn ids(body: &str) -> Vec<String> {
    let v = parse(body);
    let users = v["users"].as_array().unwrap();
    users
        .iter()
        .map(|u| u["id"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn remove_a_helper_needs_step_up_and_spares_owners_and_self() {
    let r = rig();
    let o = r.owner();
    let ed = r.editor(&o);
    let st = &r.booted.state;
    let admin = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, o.user, "Nocturne Admin", "admin")
    })
    .unwrap();
    let ad = r.step_up(&r.who(admin));
    let url = |u: lilith_store::Ulid| format!("/admin/api/users/{u}");

    assert_eq!(
        r.call("DELETE", &url(ed.user), None, false, None).await.0,
        401
    );
    let (code, _, body) = r.call("DELETE", &url(ed.user), Some(&o), true, None).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (401, Some("step_up_required"))
    );
    let up = r.step_up(&o);
    assert_eq!(
        r.call("DELETE", &url(ed.user), Some(&up), false, None)
            .await
            .0,
        403,
        "CSRF"
    );
    let eu = r.step_up(&ed);
    let (code, _, _) = r.call("DELETE", &url(admin), Some(&eu), true, None).await;
    assert_eq!(code, 403, "an editor lacks users.manage");

    let refused = |code: u16, body: &str| (code, parse(body)["error"].as_str().map(String::from));
    let (code, _, body) = r
        .call("DELETE", "/admin/api/users/nope", Some(&up), true, None)
        .await;
    assert_eq!(refused(code, &body), (404, Some("unknown_user".into())));
    let (code, _, body) = r
        .call(
            "DELETE",
            &url(lilith_store::Ulid::new()),
            Some(&up),
            true,
            None,
        )
        .await;
    assert_eq!(refused(code, &body), (404, Some("unknown_user".into())));
    let (code, _, body) = r.call("DELETE", &url(o.user), Some(&ad), true, None).await;
    assert_eq!(
        refused(code, &body),
        (409, Some("owner_removal_required".into()))
    );
    let (code, _, body) = r.call("DELETE", &url(admin), Some(&ad), true, None).await;
    assert_eq!(refused(code, &body), (409, Some("self".into())));

    let (code, _, body) = r.call("DELETE", &url(ed.user), Some(&ad), true, None).await;
    assert_eq!(code, 200, "{body}");
    let (code, _, _) = r
        .call("GET", "/admin/api/account/sessions", Some(&eu), false, None)
        .await;
    assert_eq!(code, 401, "the removed helper is signed out");
    let (_, _, body) = r
        .call("GET", "/admin/api/users", Some(&up), false, None)
        .await;
    assert!(!ids(&body).contains(&ed.user.to_string()));
    let (code, _, body) = r.call("DELETE", &url(ed.user), Some(&ad), true, None).await;
    assert_eq!(
        refused(code, &body),
        (404, Some("unknown_user".into())),
        "twice"
    );
}
