//! HEARTH-01 e2e: the owner on localhost adds a domain, makes a passkey ON the domain from
//! the link, signs in there; quick tunnels and non-owners are refused; recovery codes still
//! add a passkey on the primary.

use crate::rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use lilith_auth::webauthn::softkey::SoftKey;
use rig::{parse, rig, Rig, Who};
use serde_json::{json, Value};

const DOMAIN: &str = "https://nocturne.example";
const LOCAL: &str = "http://localhost:8787";

/// POST JSON from a browser page on `origin`, as `who` (cookie + CSRF) when given.
async fn post(r: &Rig, url: &str, origin: &str, who: Option<&Who>, body: Value) -> (u16, Value) {
    let mut b = Request::post(url)
        .header("content-type", "application/json")
        .header("origin", origin);
    if let Some(w) = who {
        b = b
            .header("cookie", w.cookie())
            .header("x-csrf-token", &w.issued.csrf);
    }
    let mut req = b.body(Body::from(body.to_string())).unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 1, 0, 9], 4000))));
    let (code, _, text) = r.send(req).await;
    (code, serde_json::from_str(&text).unwrap_or(Value::Null))
}

#[tokio::test]
async fn owner_adds_a_domain_and_signs_in_there() {
    let r = rig();
    let up = r.step_up(&r.owner());
    let add = |o: &str| json!({ "origin": o });
    let (code, v) = post(&r, "/admin/api/origins", LOCAL, Some(&up), add(DOMAIN)).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["origin"], DOMAIN);
    let link = v["link"].as_str().unwrap();
    let token = link
        .strip_prefix(&format!("{DOMAIN}/admin/add-device#"))
        .expect(link);

    // The new device opens the link on the domain: the ceremony binds to the domain rp id.
    let t = json!({ "token": token });
    let (code, v) = post(&r, "/admin/api/auth/link/begin", DOMAIN, None, t).await;
    assert_eq!(code, 200, "{v}");
    let ccr = serde_json::from_value(v["options"].clone()).unwrap();
    let mut key = SoftKey::new("domain", DOMAIN);
    let reg = key.register(&ccr);
    assert_eq!(v["options"]["publicKey"]["rp"]["id"], "nocturne.example");
    let fin = json!({ "challenge": v["challenge"], "credential": reg, "label": "Domain" });
    let (code, v) = post(&r, "/admin/api/auth/link/finish", DOMAIN, None, fin).await;
    assert_eq!(code, 200, "{v}");

    // Sign in on the domain with that passkey.
    let (code, v) = post(&r, "/admin/api/auth/sign-in/begin", DOMAIN, None, json!({})).await;
    assert_eq!(code, 200, "{v}");
    let rcr = serde_json::from_value(v["options"].clone()).unwrap();
    let fin = json!({ "challenge": v["challenge"], "credential": key.sign(&rcr) });
    let (code, v) = post(&r, "/admin/api/auth/sign-in/finish", DOMAIN, None, fin).await;
    assert_eq!(code, 200, "{v}");

    // The same passkey presented on localhost is refused (bound to the domain rp id).
    let (_, v) = post(&r, "/admin/api/auth/sign-in/begin", LOCAL, None, json!({})).await;
    let rcr = serde_json::from_value(v["options"].clone()).unwrap();
    let fin = json!({ "challenge": v["challenge"], "credential": key.sign(&rcr) });
    let (code, _) = post(&r, "/admin/api/auth/sign-in/finish", LOCAL, None, fin).await;
    assert_eq!(code, 401);

    let (code, _, v) = r
        .call("GET", "/admin/api/origins", Some(&up), false, None)
        .await;
    assert_eq!(code, 200);
    assert_eq!(parse(&v)["origins"], json!([LOCAL, DOMAIN]));
}

#[tokio::test]
async fn quick_tunnels_non_owners_and_stale_step_up_are_refused() {
    let r = rig();
    let owner = r.owner();
    let tunnel = json!({ "origin": "https://quiet-owl-1.trycloudflare.com" });
    let up = r.step_up(&owner);
    let (code, v) = post(&r, "/admin/api/origins", LOCAL, Some(&up), tunnel).await;
    assert_eq!((code, v["error"].as_str()), (400, Some("ephemeral_origin")));
    let ip = json!({ "origin": "https://192.0.2.7" });
    let (code, v) = post(&r, "/admin/api/origins", LOCAL, Some(&up), ip).await;
    assert_eq!((code, v["error"].as_str()), (400, Some("bad_origin")));
    let editor = r.step_up(&r.editor(&up));
    let d = json!({ "origin": DOMAIN });
    let (code, _) = post(&r, "/admin/api/origins", LOCAL, Some(&editor), d.clone()).await;
    assert_eq!(code, 403);
    let fresh = r.who(owner.user); // signed in, no step-up
    let (code, _) = post(&r, "/admin/api/origins", LOCAL, Some(&fresh), d).await;
    assert_eq!(code, 401, "step-up required");
    let (_, _, v) = r
        .call("GET", "/admin/api/origins", Some(&up), false, None)
        .await;
    assert_eq!(parse(&v)["origins"], json!([LOCAL]));
}

#[tokio::test]
async fn recovery_codes_still_add_a_passkey_after_a_domain_is_added() {
    let r = rig();
    let up = r.step_up(&r.owner());
    let d = json!({ "origin": DOMAIN });
    let (code, _) = post(&r, "/admin/api/origins", LOCAL, Some(&up), d).await;
    assert_eq!(code, 200);
    let (code, _, body) = r
        .call(
            "POST",
            "/admin/api/account/recovery",
            Some(&up),
            true,
            Some("{}"),
        )
        .await;
    assert_eq!(code, 200);
    let rc = parse(&body)["codes"][0].as_str().unwrap().to_string();
    let c = json!({ "code": rc });
    let (code, v) = post(&r, "/admin/api/auth/recovery/begin", LOCAL, None, c).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["options"]["publicKey"]["rp"]["id"], "localhost");
    let ccr = serde_json::from_value(v["options"].clone()).unwrap();
    let mut key = SoftKey::new("recovered", LOCAL);
    let fin =
        json!({ "challenge": v["challenge"], "credential": key.register(&ccr), "label": "Back" });
    let (code, v) = post(&r, "/admin/api/auth/recovery/finish", LOCAL, None, fin).await;
    assert_eq!(code, 200, "{v}");
}
