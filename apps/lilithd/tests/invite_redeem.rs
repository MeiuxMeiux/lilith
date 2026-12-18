//! OH-39: an invite link is redeemed over HTTP. `POST /admin/api/invites/redeem/begin`
//! {token, name} -> creation options; `.../finish` -> a session. Unknown 404, used 409,
//! expired 410, a minter who lost the right = 403 and the invite burned; an owner
//! invite seats a second owner only once the passkey is saved. Fixture product "Nocturne".

use crate::rig;

use lilith_auth::rbac;
use lilith_auth::webauthn::softkey::SoftKey;
use lilith_auth::webauthn::CreationChallengeResponse;
use lilith_store::Ulid;
use lilithd::audit::ChainHook;
use rig::{parse, rig, Rig};
use serde_json::json;

const BEGIN: &str = "/admin/api/invites/redeem/begin";
const FINISH: &str = "/admin/api/invites/redeem/finish";
const HOUR: i64 = 3_600_000;

fn mint(r: &Rig, actor: Ulid, role: &str) -> String {
    let st = &r.booted.state;
    let m = st
        .setup
        .mint_invite(&st.store, &ChainHook, actor, true, role, HOUR);
    m.unwrap().token
}

async fn begin(r: &Rig, token: &str, name: &str) -> (u16, serde_json::Value) {
    let b = json!({ "token": token, "name": name }).to_string();
    let (code, _, body) = r.call("POST", BEGIN, None, false, Some(&b)).await;
    (code, serde_json::from_str(&body).unwrap_or_default())
}

fn role(r: &Rig, u: Ulid) -> String {
    let st = &r.booted.state;
    st.store.read(|c| Ok(rbac::role_of(c, u))).unwrap().unwrap()
}

#[tokio::test]
async fn unknown_used_and_expired_are_told_apart() {
    let r = rig();
    let o = r.owner();
    let (code, v) = begin(&r, &"ab".repeat(24), "Nocturne Guest").await;
    assert_eq!((code, v["error"].as_str()), (404, Some("invite_unknown")));

    let t = mint(&r, o.user, "member");
    assert_eq!(begin(&r, &t, "Nocturne Guest").await.0, 200);
    let (code, v) = begin(&r, &t, "Again").await;
    assert_eq!((code, v["error"].as_str()), (409, Some("invite_used")));

    let t = mint(&r, o.user, "member");
    let st = &r.booted.state;
    let q = "UPDATE invites SET expires_ms = 1 WHERE used_ms IS NULL";
    st.store.write(|c| c.execute(q, ())).unwrap();
    let (code, v) = begin(&r, &t, "Late").await;
    assert_eq!((code, v["error"].as_str()), (410, Some("invite_expired")));
    assert_eq!(
        begin(&r, &t, "Late").await.0,
        409,
        "an expired invite stays burned"
    );
}

#[tokio::test]
async fn a_minter_who_lost_the_right_burns_the_invite() {
    let r = rig();
    let o = r.owner();
    let st = &r.booted.state;
    let admin = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, o.user, "Nocturne Admin", "admin")
    })
    .unwrap();
    let t = mint(&r, admin, "editor");
    rbac::in_tx(&st.store, |c| {
        rbac::set_role(c, &ChainHook, o.user, admin, "member")
    })
    .unwrap();
    let (code, v) = begin(&r, &t, "Nocturne Writer").await;
    assert_eq!((code, v["error"].as_str()), (403, Some("invite_refused")));
    assert_eq!(begin(&r, &t, "Nocturne Writer").await.0, 409, "burned");
    let (code, v) = begin(&r, &mint(&r, o.user, "member"), " ").await;
    assert_eq!((code, v["error"].as_str()), (400, Some("bad_name")));
}

#[tokio::test]
async fn an_owner_invite_seats_a_second_owner_after_the_passkey() {
    let r = rig();
    let o = r.owner();
    let t = mint(&r, o.user, "owner");
    let (code, v) = begin(&r, "", "x").await;
    assert_eq!(code, 404, "{v}");
    let (code, v) = begin(&r, &t, "Nocturne Co").await;
    assert_eq!(code, 200, "{v}");
    let ccr: CreationChallengeResponse = serde_json::from_value(v["options"].clone()).unwrap();
    let st = &r.booted.state;
    let mut key = SoftKey::new("co", &st.origin);
    let fin = json!({
        "challenge": v["challenge"],
        "credential": key.register(&ccr),
        "label": "Laptop",
    });
    let bad = json!({ "challenge": "nope", "credential": fin["credential"] }).to_string();
    let (code, _, _) = r.call("POST", FINISH, None, false, Some(&bad)).await;
    assert_eq!(code, 400);

    let (code, res, body) = r
        .call("POST", FINISH, None, false, Some(&fin.to_string()))
        .await;
    assert_eq!(code, 200, "{body}");
    assert!(parse(&body)["csrf"].as_str().is_some_and(|c| !c.is_empty()));
    assert!(res.headers().get("set-cookie").is_some(), "signed in");
    let co: (Ulid,) = st
        .store
        .read(|c| {
            c.one(
                "SELECT id FROM users WHERE display_name = 'Nocturne Co'",
                (),
            )
        })
        .unwrap();
    assert_eq!(role(&r, co.0), "owner");
    assert_eq!(role(&r, o.user), "owner", "the first owner stays");
}

#[tokio::test]
async fn guessing_tokens_is_rate_limited() {
    let r = rig();
    let mut last = 0;
    for t in (0..7).map(|i| format!("{i:048x}")) {
        last = begin(&r, &t, "Nocturne Guest").await.0;
    }
    assert_eq!(last, 429, "the limiter caps guesses from one client");
}
