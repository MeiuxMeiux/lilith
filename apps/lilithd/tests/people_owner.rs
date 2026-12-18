//! Co-owner over HTTP: owner invite (step-up, owner only, 3 a day, revoke), the real
//! passkey ceremony is what makes the invitee an owner, and another owner is demoted
//! only through the delayed owner-removal route, which the target sees and cancels.

use crate::rig;

use lilith_auth::rbac;
use lilith_auth::webauthn::softkey::SoftKey;
use lilithd::audit::ChainHook;
use rig::{parse, rig, Rig};

const INVITE: &str = "/admin/api/invites";
const OWNER: Option<&str> = Some("{\"role\":\"owner\",\"ttl_ms\":3600000}");

fn role(r: &Rig, u: lilith_store::Ulid) -> String {
    let st = &r.booted.state;
    st.store.read(|c| Ok(rbac::role_of(c, u))).unwrap().unwrap()
}

#[tokio::test]
async fn owner_invite_seats_a_co_owner_only_after_the_passkey() {
    let r = rig();
    let o = r.owner();
    let ed = r.editor(&o);
    let (code, _, body) = r.call("POST", INVITE, Some(&o), true, OWNER).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (401, Some("step_up_required"))
    );
    let (code, _, _) = r
        .call("POST", INVITE, Some(&r.step_up(&ed)), true, OWNER)
        .await;
    assert_eq!(code, 403, "an editor never mints owner");
    let up = r.step_up(&o);
    let (code, _, body) = r.call("POST", INVITE, Some(&up), true, OWNER).await;
    assert_eq!(code, 200, "{body}");
    let token = parse(&body)["token"].as_str().unwrap().to_string();

    let st = &r.booted.state;
    let (ch, ccr) = st
        .setup
        .redeem_invite(&st.store, &ChainHook, &token, "Nocturne Co")
        .unwrap();
    let mut key = SoftKey::new("co", &st.origin);
    let co = st
        .setup
        .redeem_invite(&st.store, &ChainHook, &token, "Again");
    assert!(co.is_err(), "one use");
    let (co, _) = st
        .setup
        .finish_invite(&st.store, &ChainHook, ch, &key.register(&ccr), "Laptop")
        .unwrap();
    assert_eq!(role(&r, co), "owner");

    for want in [200, 429] {
        let (code, _, body) = r.call("POST", INVITE, Some(&up), true, OWNER).await;
        assert_eq!(code, want, "{body}");
        if want == 200 {
            let id = parse(&body)["id"].as_str().unwrap().to_string();
            let url = format!("/admin/api/owner-invites/{id}");
            let (code, _, _) = r.call("DELETE", &url, Some(&o), true, None).await;
            assert_eq!(code, 401, "revoke needs step-up");
            let (code, _, body) = r.call("DELETE", &url, Some(&up), true, None).await;
            assert_eq!(code, 200, "{body}");
            let (code, _, _) = r.call("POST", INVITE, Some(&up), true, OWNER).await;
            assert_eq!(code, 200, "third of the day");
        }
    }
}

#[tokio::test]
async fn another_owner_is_demoted_only_by_the_delayed_removal() {
    let r = rig();
    let o = r.owner();
    let st = &r.booted.state;
    let b = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, o.user, "Nocturne Second", "owner")
    })
    .unwrap();
    let (bw, up) = (r.who(b), r.step_up(&o));
    let ed = r.editor(&o);
    let role_url = format!("/admin/api/users/{b}/role");
    let admin = Some("{\"role\":\"admin\"}");
    let (code, _, body) = r.call("PUT", &role_url, Some(&up), true, admin).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (409, Some("owner_removal_required"))
    );

    let url = format!("/admin/api/users/{b}/owner-removal");
    let (code, _, _) = r.call("POST", &url, Some(&o), true, Some("{}")).await;
    assert_eq!(code, 401, "start needs step-up");
    let (code, _, body) = r.call("POST", &url, Some(&up), true, admin_to()).await;
    assert_eq!(code, 202, "{body}");
    assert!(parse(&body)["pending"]["due_ms"].as_i64().is_some());
    let (code, _, body) = r.call("GET", &url, Some(&bw), false, None).await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(
        parse(&body)["pending"]["to_role"],
        "admin",
        "the target sees it"
    );
    let (code, _, _) = r.call("GET", &url, Some(&ed), false, None).await;
    assert_eq!(code, 403);
    let (code, _, body) = r.call("POST", &url, Some(&up), true, Some("{}")).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (409, Some("removal_not_due"))
    );
    let (code, _, _) = r.call("DELETE", &url, Some(&ed), true, None).await;
    assert_eq!(code, 403, "only the target or the starter cancels");
    let (code, _, body) = r.call("DELETE", &url, Some(&bw), true, None).await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(role(&r, b), "owner");
    let n = "SELECT COUNT(*) FROM audit_log WHERE action = 'setup.OwnerStep'";
    let got = st.store.read(|c| c.one::<(i64,)>(n, []));
    assert_eq!(got.unwrap().0, 2, "started + cancelled are audited");
}

fn admin_to() -> Option<&'static str> {
    Some("{\"to_role\":\"admin\"}")
}
