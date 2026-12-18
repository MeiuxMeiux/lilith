//! MSG-03b Twilio inbound on the live app (`--features sms`): the host computes the
//! HMAC-SHA1 in the vault, keyed by `sms/twilio_auth_token`. No token = 403 and nothing
//! written; a wrong signature = 403; a signed STOP (independent Python hmac+base64
//! reference over the rig's mount URL) answers empty TwiML and writes one sealed opt-out.
#![cfg(feature = "sms")]

use crate::rig;
use crate::sms_kit;

use axum::body::Body;
use axum::http::Request;
use rig::rig;
use sms_kit::count;

const TOKEN: &[u8] = b"nocturne-twilio-test-token";
/// Python: base64(hmac.new(TOKEN, BASE + "/hook/twilio" + "".join(k+v for k,v in
/// sorted(params)), sha1)) for the form below with Body STOP / hello.
const STOP_SIG: &str = "Vlon4PEWCAdSBq8UJeqddxfaQow=";
const HELLO_SIG: &str = "HuXMHj52YYrFbmgtBDk6J7ynJ7c=";
const OPTOUTS: &str = "SELECT COUNT(*) FROM sms_optouts_sealed";

fn twilio(body: &str, sig: &str) -> Request<Body> {
    let p = [
        ("From", "+15550100042"),
        ("Body", body),
        ("MessageSid", "SM00000000000000000000000000000002"),
        ("To", "+15550100099"),
    ];
    let form: String = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(p)
        .finish();
    Request::post("/p/sms/hook/twilio")
        .header("content-type", "application/x-www-form-urlencoded")
        .header("x-twilio-signature", sig)
        .body(Body::from(form))
        .unwrap()
}

#[tokio::test]
async fn twilio_hooks_verify_in_the_vault_and_stop_lands() {
    let r = rig();
    r.booted.state.plugins.enable("sms").unwrap();
    let (c, _, _) = r.send(twilio("STOP", STOP_SIG)).await;
    assert_eq!(c, 403, "no auth token in the vault yet");
    assert_eq!(count(&r, OPTOUTS), 0);

    r.booted.vault.put("sms/twilio_auth_token", TOKEN).unwrap();
    let (c, _, _) = r.send(twilio("STOP", HELLO_SIG)).await;
    assert_eq!(c, 403, "signature over another body");
    assert_eq!(count(&r, OPTOUTS), 0);

    let (c, res, text) = r.send(twilio("hello", HELLO_SIG)).await;
    assert_eq!(c, 200, "{text}");
    assert_eq!(count(&r, OPTOUTS), 0, "hello is not an opt-out");
    let (c, _, text) = r.send(twilio("STOP", STOP_SIG)).await;
    assert_eq!(c, 200, "{text}");
    assert!(text.contains("<Response/>"), "{text}");
    let ct = res.headers().get("content-type").unwrap().to_str().unwrap();
    assert!(ct.starts_with("text/xml"), "{ct}");
    assert_eq!(count(&r, OPTOUTS), 1);
}

/// MSG-03c: a signed reply joins the booking that typed the number; STOP only opts out.
#[cfg(feature = "intake")]
#[tokio::test]
async fn a_signed_reply_threads_into_the_booking_that_typed_the_number() {
    use lilith_plugin_intake::{request::NewRequest, Intake};
    let r = rig();
    r.booted.state.plugins.enable("sms").unwrap();
    r.booted.state.plugins.enable("intake").unwrap();
    r.booted.vault.put("sms/twilio_auth_token", TOKEN).unwrap();
    let store = r.booted.state.store.clone();
    let on = r#"{"requests":{"enabled":true,"days":"mon,tue,wed,thu,fri,sat,sun"}}"#;
    let intake = Intake::new(store, std::sync::Arc::new(move || Some(on.to_owned())));
    let mut details = serde_json::Map::new();
    details.insert("phone".into(), "(555) 010-0042".into());
    let day = 86_400_000
        * (std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .unwrap()
            .as_millis() as i64
            / 86_400_000
            + 7);
    let n = NewRequest {
        email: "ada@nocturne.example",
        name: "Ada Nocturne",
        start_ms: day + 20 * 3_600_000,
        end_ms: day + 23 * 3_600_000,
        details,
        source: "site:book",
    };
    let id = intake
        .submit_request(&n, lilith_anansi::Verdict::Ham)
        .unwrap()
        .to_string();
    let (c, _, text) = r.send(twilio("hello", HELLO_SIG)).await;
    assert_eq!(c, 200, "{text}");
    let t = intake.thread(&id).unwrap();
    assert_eq!(t.len(), 1, "{t:?}");
    assert_eq!((t[0].dir.as_str(), t[0].body.as_str()), ("in", "hello"));
    let (c, _, _) = r.send(twilio("STOP", STOP_SIG)).await;
    assert_eq!(c, 200);
    assert_eq!(
        intake.thread(&id).unwrap().len(),
        1,
        "a keyword is consent, not a reply"
    );
    assert_eq!(count(&r, OPTOUTS), 1);
}
