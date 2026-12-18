//! DD-12W Stripe mount: the `pay:stripe` cap is in the boot registry; with no keys the
//! webhook refuses (503) and the admin status says off + test mode; once keyed, a bad or
//! missing signature is 400 and a correctly signed unknown event is a 200 no-op.
//! Nothing outbound: the webhook is inbound only and egress is replay-only in the rig.

use crate::rig;

use axum::body::Body;
use axum::http::Request;
use lilith_pay::stripe::{key_name, webhook_name, CAP};
use lilithd::wire::pay_stripe_routes::{STATUS, WEBHOOK};
use sha2::{Digest, Sha256};

const WHSEC: &[u8] = b"whsec_nocturne_test_only";

fn hmac(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut k = [0u8; 64];
    k[..key.len()].copy_from_slice(key);
    let pad = |b: u8| k.iter().map(|x| x ^ b).collect::<Vec<u8>>();
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(msg)
        .finalize();
    let outer = Sha256::new().chain_update(pad(0x5c)).chain_update(inner);
    outer.finalize().to_vec()
}

fn sign(body: &str, t: i64) -> String {
    let tag = hmac(WHSEC, format!("{t}.{body}").as_bytes());
    let hex: String = tag.iter().map(|b| format!("{b:02x}")).collect();
    format!("t={t},v1={hex}")
}

fn now() -> i64 {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    d.unwrap().as_secs() as i64
}

async fn hook(r: &rig::Rig, body: &str, sig: Option<&str>) -> (u16, serde_json::Value) {
    let mut b = Request::builder().method("POST").uri(WEBHOOK);
    if let Some(s) = sig {
        b = b.header("stripe-signature", s);
    }
    let (code, _, text) = r.send(b.body(Body::from(body.to_string())).unwrap()).await;
    (code, rig::parse(&text))
}

const EVENT: &str =
    r#"{"id":"evt_nocturne_1","type":"customer.created","livemode":false,"data":{"object":{}}}"#;

#[test]
fn boot_registry_has_the_stripe_cap() {
    let reg = lilithd::wire::egress_registry();
    assert!(
        reg.get(CAP).is_some(),
        "pay:stripe missing from the boot registry"
    );
}

#[tokio::test]
async fn unkeyed_is_off_and_refuses() {
    let r = rig::rig();
    let owner = r.owner();
    let (code, _, text) = r.call("GET", STATUS, Some(&owner), false, None).await;
    let v = rig::parse(&text);
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["enabled"], false);
    assert_eq!(v["test_mode"], true);
    assert_eq!(v["key"], key_name(true));
    assert_eq!(v["webhook_set"], false);
    let (code, v) = hook(&r, EVENT, Some(&sign(EVENT, now()))).await;
    assert_eq!(
        (code, v["error"].as_str()),
        (503, Some("stripe_off")),
        "{v}"
    );
    let (code, _, _) = r.call("GET", STATUS, None, false, None).await;
    assert_eq!(code, 401, "status needs a session");
}

#[tokio::test]
async fn keyed_webhook_checks_the_signature() {
    let r = rig::rig();
    let vault = &r.booted.vault;
    vault.put(key_name(true), b"sk_test_nocturne").unwrap();
    // Only the API key: still off until the webhook secret is stored too.
    let (code, _) = hook(&r, EVENT, Some(&sign(EVENT, now()))).await;
    assert_eq!(code, 503);
    vault.put(webhook_name(true), WHSEC).unwrap();

    let forged = sign(&EVENT.replace("customer", "invoice"), now());
    let (code, v) = hook(&r, EVENT, Some(&forged)).await;
    assert_eq!(
        (code, v["outcome"].as_str()),
        (400, Some("bad_signature")),
        "{v}"
    );
    let (code, _) = hook(&r, EVENT, None).await;
    assert_eq!(code, 400);
    let (code, v) = hook(&r, EVENT, Some(&sign(EVENT, now() - 3600))).await;
    assert_eq!((code, v["outcome"].as_str()), (400, Some("stale")), "{v}");

    let (code, v) = hook(&r, EVENT, Some(&sign(EVENT, now()))).await;
    assert_eq!((code, v["outcome"].as_str()), (200, Some("ignored")), "{v}");

    let owner = r.owner();
    let (_, _, text) = r.call("GET", STATUS, Some(&owner), false, None).await;
    let v = rig::parse(&text);
    assert_eq!(
        (v["enabled"].as_bool(), v["webhook_set"].as_bool()),
        (Some(true), Some(true))
    );
    assert!(
        !text.contains("sk_test") && !text.contains("whsec"),
        "no values: {text}"
    );
}
