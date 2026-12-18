//! MSG-03: Twilio inbound. The signature matches an independent reference (Python hmac +
//! base64 over the documented message: URL + params sorted by name as name+value); junk,
//! tampering, a wrong key and no key are refused before anything is read; a verified STOP
//! lands in the opt-out log even when the hook panics; the route refuses everything until
//! the host wires the vault's HMAC-SHA1 (the default).

use crate::common;
use crate::web_rig;

use axum::http::StatusCode;
use common::*;
use hmac13::{Hmac, KeyInit, Mac};
use lilith_plugin_sms::sig::SigRefusal;
use lilith_plugin_sms::twilio_sig::{verify, TWILIO_HEADER};
use lilith_plugin_sms::{HookOutcome, Keyword, Webhook};
use sha1::Sha1;

const URL: &str = "https://nocturne.example/p/sms/hook/twilio";
const KEY: &[u8] = b"twilio-test-token";
/// Python: base64(hmac.new(KEY, URL + "".join(k+v for k,v in sorted(p)), sha1)).
const STOP_SIG: &str = "vdeUOqBGpAuf2/DLAq6ZYp7GHH0=";
const HELLO_SIG: &str = "hba5xpDLcsJH5jIWmzyR/Tw6dbU=";

fn mac(key: &[u8], m: &[u8]) -> Option<[u8; 20]> {
    let mut h = <Hmac<Sha1> as KeyInit>::new_from_slice(key).ok()?;
    h.update(m);
    Some(h.finalize().into_bytes().into())
}

fn form(body: &str) -> Vec<(String, String)> {
    let sid = "SM00000000000000000000000000000001";
    [
        ("From", "+17275550134"),
        ("Body", body),
        ("MessageSid", sid),
        ("To", "+18885550199"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

#[test]
fn matches_the_reference_and_refuses_the_rest() {
    let tag = |m: &[u8]| mac(KEY, m);
    assert_eq!(verify(&tag, URL, &form("STOP"), Some(STOP_SIG)), Ok(()));
    assert_eq!(verify(&tag, URL, &form("hello"), Some(HELLO_SIG)), Ok(()));
    let cases = [
        (form("STOP"), None, SigRefusal::Unsigned),
        (form("STOP"), Some("  "), SigRefusal::Unsigned),
        (form("STOP"), Some("not base64!"), SigRefusal::Malformed),
        (form("STOP"), Some("c2hvcnQ="), SigRefusal::Malformed),
        (form("start"), Some(STOP_SIG), SigRefusal::Mismatch),
        (form("STOP"), Some(HELLO_SIG), SigRefusal::Mismatch),
    ];
    for (p, s, want) in cases {
        assert_eq!(verify(&tag, URL, &p, s), Err(want), "{s:?}");
    }
    let other = format!("{URL}?x=1");
    assert_eq!(
        verify(&tag, &other, &form("STOP"), Some(STOP_SIG)),
        Err(SigRefusal::Mismatch)
    );
    let wrong = |m: &[u8]| mac(b"another-token", m);
    assert_eq!(
        verify(&wrong, URL, &form("STOP"), Some(STOP_SIG)),
        Err(SigRefusal::Mismatch)
    );
    let none = |_: &[u8]| None;
    assert_eq!(
        verify(&none, URL, &form("STOP"), Some(STOP_SIG)),
        Err(SigRefusal::NoSecret)
    );
}

#[test]
fn a_verified_stop_lands_even_when_the_hook_panics() {
    let r = rig();
    let s = r.ready();
    let p = form("STOP");
    let wh = Webhook {
        url: URL,
        params: &p,
        signature: Some(STOP_SIG),
    };
    let h = s
        .twilio_inbound(&|m| mac(KEY, m), &wh, |_| panic!("hook"))
        .unwrap();
    assert_eq!(
        (h.inbound.keyword, h.hook),
        (Some(Keyword::Stop), HookOutcome::Panicked)
    );
    assert_eq!(h.inbound.from, "+17275550134");
    assert!(s.is_opted_out("+17275550134").unwrap());
    let bad = Webhook {
        signature: Some(HELLO_SIG),
        ..wh
    };
    let ran = std::cell::Cell::new(false);
    assert!(s
        .twilio_inbound(&|m| mac(KEY, m), &bad, |_| {
            ran.set(true);
            Ok(())
        })
        .is_err());
    assert!(!ran.get(), "no hook for a refused webhook");
}

#[tokio::test]
async fn the_route_refuses_until_the_host_wires_hmac_sha1() {
    let w = web_rig::web();
    let pairs = [("From", "+17275550134"), ("Body", "STOP")];
    for sig in [None, Some(STOP_SIG)] {
        let mut req = web_rig::hook("/hook/twilio", &pairs, None);
        if let Some(s) = sig {
            req.headers_mut().insert(TWILIO_HEADER, s.parse().unwrap());
        }
        let (c, v) = web_rig::send(&w.app, req).await;
        assert_eq!(
            (c, v["error"].as_str()),
            (StatusCode::FORBIDDEN, Some("sms.signature"))
        );
    }
}
