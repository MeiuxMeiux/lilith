//! LILITH-R3-17 over HTTP: start -> passkey approval in the browser -> code + verifier ->
//! session. The app link is fixed and a code works once. Fixture "Nocturne", soft passkeys.

use crate::rig;

use lilith_auth::app_handoff::s256;
use lilith_auth::webauthn::softkey::SoftKey;
use lilith_auth::webauthn::{CreationChallengeResponse, RequestChallengeResponse};
use lilith_store::Ulid;
use lilithd::audit::ChainHook;
use rig::{rig, Rig};
use serde_json::{json, Value};

const LINK: &str = "lilith-app://sign-in?code=";
const APP: &str = "/admin/api/auth/app";
const VERIFIER: &str = "nocturne-verifier-0123456789-abcdefghijklmnopqrstuvwxyz";

async fn post(r: &Rig, url: &str, b: Value) -> (u16, Value) {
    let (code, _, body) = r.call("POST", url, None, false, Some(&b.to_string())).await;
    (code, serde_json::from_str(&body).unwrap_or_default())
}

/// A member with a real (soft) passkey, made through an invite.
async fn member(r: &Rig) -> SoftKey {
    let (st, o) = (&r.booted.state, r.owner());
    let (s, hook) = (&st.store, &ChainHook);
    let m = st
        .setup
        .mint_invite(s, hook, o.user, true, "member", 3_600_000);
    let ask = json!({ "token": m.unwrap().token, "name": "Nocturne Guest" });
    let (_, v) = post(r, "/admin/api/invites/redeem/begin", ask).await;
    let ccr: CreationChallengeResponse = serde_json::from_value(v["options"].clone()).unwrap();
    let mut key = SoftKey::new("guest", &st.origin);
    let made = key.register(&ccr);
    let fin = json!({ "challenge": v["challenge"], "credential": made, "label": "Phone" });
    let (code, v) = post(r, "/admin/api/invites/redeem/finish", fin).await;
    assert_eq!(code, 200, "{v}");
    key
}

/// The request token out of a fresh start.
async fn start(r: &Rig) -> String {
    let ask = json!({ "challenge": s256(VERIFIER) });
    let (code, v) = post(r, &format!("{APP}/start"), ask).await;
    assert_eq!(code, 200, "{v}");
    let page = v["page"].as_str().unwrap();
    page.strip_prefix("/admin/app-sign-in#").unwrap().into()
}

/// The approval body: `request` plus a passkey assertion made now.
async fn approval(r: &Rig, key: &mut SoftKey, request: &str) -> Value {
    let (_, v) = post(r, "/admin/api/auth/sign-in/begin", json!({})).await;
    let rcr: RequestChallengeResponse = serde_json::from_value(v["options"].clone()).unwrap();
    json!({ "request": request, "challenge": v["challenge"], "credential": key.sign(&rcr) })
}

async fn code(r: &Rig, key: &mut SoftKey) -> String {
    let ask = approval(r, key, &start(r).await).await;
    let (code, v) = post(r, &format!("{APP}/approve"), ask).await;
    assert_eq!(code, 200, "{v}");
    let link = v["redirect"].as_str().unwrap();
    link.strip_prefix(LINK).unwrap().into()
}

fn count(r: &Rig, q: &str) -> i64 {
    let st = &r.booted.state;
    st.store.read(|c| c.one::<(i64,)>(q, ())).unwrap().0
}

#[tokio::test]
async fn a_browser_passkey_signs_the_app_in_once() {
    let r = rig();
    let mut key = member(&r).await;
    let before = count(&r, "SELECT COUNT(*) FROM sessions");
    let c = code(&r, &mut key).await;
    let after = count(&r, "SELECT COUNT(*) FROM sessions");
    assert_eq!(after, before, "approving signs no browser in");
    let url = format!("{APP}/redeem");
    let good = json!({ "code": c, "verifier": VERIFIER }).to_string();
    let (status, res, body) = r.call("POST", &url, None, false, Some(&good)).await;
    assert_eq!(status, 200, "{body}");
    let cookie = res.headers()["set-cookie"].to_str().unwrap();
    let token = cookie.split(['=', ';']).nth(1).unwrap();
    let st = &r.booted.state;
    assert!(st.sessions.resolve(&st.store, token).is_ok());
    let chain = "SELECT COUNT(*) FROM audit_log WHERE action LIKE 'app_handoff.%'";
    assert_eq!(count(&r, chain), 2, "approved + redeemed");
    let leak = format!("SELECT COUNT(*) FROM audit_log WHERE instr(data, '{c}')");
    assert_eq!(count(&r, &leak), 0);

    let (status, v) = post(&r, &url, serde_json::from_str(&good).unwrap()).await;
    assert_eq!((status, v["error"].as_str()), (401, Some("bad_code")));

    let linked = "SELECT COUNT(*) FROM device_sessions d JOIN passkeys p
                  ON p.id = d.passkey_id JOIN sessions s ON s.id = d.session_id
                  WHERE p.label = 'Phone' AND s.label = 'app'";
    assert_eq!(count(&r, linked), 1, "removing the passkey finds it");
}

#[tokio::test]
async fn a_wrong_verifier_or_a_junk_code_is_401() {
    let r = rig();
    let mut key = member(&r).await;
    let url = format!("{APP}/redeem");
    let c = code(&r, &mut key).await;
    let bad = json!({ "code": c, "verifier": "someone-elses-verifier" });
    assert_eq!(post(&r, &url, bad).await.0, 401);
    let good = json!({ "code": c, "verifier": VERIFIER });
    assert_eq!(post(&r, &url, good).await.0, 401, "burned");
    let junk = json!({ "code": "junk", "verifier": VERIFIER });
    assert_eq!(post(&r, &url, junk).await.0, 401);
}

#[tokio::test]
async fn nobody_can_name_another_redirect() {
    let r = rig();
    let mut key = member(&r).await;
    let evil = "https://attacker.example/";
    for field in ["redirect", "redirect_uri", "return_to"] {
        let ask = json!({ "challenge": s256(VERIFIER), field: evil });
        assert_eq!(post(&r, &format!("{APP}/start"), ask).await.0, 422);
        let mut ask = approval(&r, &mut key, &start(&r).await).await;
        ask[field] = evil.into();
        assert_eq!(post(&r, &format!("{APP}/approve"), ask).await.0, 422);
    }
    let ask = approval(&r, &mut key, &start(&r).await).await;
    let (status, v) = post(&r, &format!("{APP}/approve?redirect_uri={evil}"), ask).await;
    let link = v["redirect"].as_str().unwrap();
    assert!(status == 200 && link.starts_with(LINK));
}

#[tokio::test]
async fn a_session_alone_cannot_approve_and_a_request_is_spent_once() {
    let r = rig();
    let mut key = member(&r).await;
    let url = format!("{APP}/approve");
    let req = start(&r).await;
    let ask = approval(&r, &mut key, &req).await;
    assert_eq!(post(&r, &url, ask.clone()).await.0, 200);
    assert_eq!(post(&r, &url, ask).await.0, 401, "the assertion is spent");
    let again = approval(&r, &mut key, &req).await;
    let (status, v) = post(&r, &url, again).await;
    assert_eq!((status, &v["error"]), (410, &json!("bad_request_token")));
    let st = &r.booted.state;
    let q = "SELECT id FROM users WHERE role = 'owner'";
    let w = r.who(st.store.read(|c| c.one::<(Ulid,)>(q, ())).unwrap().0);
    let bare = json!({ "request": start(&r).await }).to_string();
    let (status, _, _) = r.call("POST", &url, Some(&w), true, Some(&bare)).await;
    assert_eq!(status, 422, "no assertion, no approval");
}
