//! Signed webhooks only; STOP lands even when the business hook errs or panics.

use crate::common;

use common::*;
use lilith_plugin_sms::sig::SigRefusal;
use lilith_plugin_sms::{sig, HookOutcome, Keyword, Refusal, SmsError, Webhook};

const URL: &str = "https://nocturne.example/p/sms/inbound";

fn refused(
    s: &lilith_plugin_sms::Sms,
    key: &[u8],
    url: &str,
    p: &[(String, String)],
    sig: Option<&str>,
) -> SigRefusal {
    let wh = Webhook {
        url,
        params: p,
        signature: sig,
    };
    let hook = |_: &lilith_plugin_sms::Inbound| -> Result<(), String> {
        panic!("hook ran for a refused webhook")
    };
    match s
        .inbound(&|m| sig::tag_with(key, m), &wh, hook)
        .unwrap_err()
    {
        SmsError::Signature(r) => r,
        other => panic!("expected a signature refusal, got {other}"),
    }
}

#[test]
fn unsigned_tampered_and_wrong_key_are_refused() {
    let r = rig();
    let s = r.ready();
    let p = params(TO, "STOP");
    let good = sig::sign(SECRET, URL, &p);
    let g = Some(good.as_str());
    assert_eq!(refused(&s, SECRET, URL, &p, None), SigRefusal::Unsigned);
    let tampered = params(TO, "START");
    assert_eq!(refused(&s, SECRET, URL, &tampered, g), SigRefusal::Mismatch);
    let other = "https://nocturne.example/other";
    assert_eq!(refused(&s, SECRET, other, &p, g), SigRefusal::Mismatch);
    let junk = Some("zz-not-hex");
    assert_eq!(refused(&s, SECRET, URL, &p, junk), SigRefusal::Malformed);
    assert_eq!(refused(&s, b"", URL, &p, g), SigRefusal::NoSecret);
    assert_eq!(refused(&s, b"wrong-key", URL, &p, g), SigRefusal::Mismatch);
    s.send(&msg("still-in")).unwrap();
}

#[test]
fn stop_is_processed_even_if_the_hook_panics_or_errs() {
    let r = rig();
    let s = r.ready();
    let p = params(TO, "STOP");
    let good = sig::sign(SECRET, URL, &p);
    let wh = Webhook {
        url: URL,
        params: &p,
        signature: Some(&good),
    };
    let h = s
        .inbound(&|m| sig::tag_with(SECRET, m), &wh, |_| {
            panic!("business hook exploded")
        })
        .unwrap();
    assert_eq!(h.hook, HookOutcome::Panicked);
    assert_eq!(h.inbound.keyword, Some(Keyword::Stop));
    let e = s.send(&msg("after-panic")).unwrap_err();
    assert!(matches!(e, SmsError::Refused(Refusal::OptedOut)), "{e}");

    let p = params("+15550100002", "unsubscribe");
    let good = sig::sign(SECRET, URL, &p);
    let wh = Webhook {
        url: URL,
        params: &p,
        signature: Some(&good),
    };
    let h = s
        .inbound(&|m| sig::tag_with(SECRET, m), &wh, |_| {
            Err("hook failed".into())
        })
        .unwrap();
    assert_eq!(h.hook, HookOutcome::Err("hook failed".into()));
    let mut m = msg("after-err");
    m.to = "+15550100002".into();
    assert!(matches!(
        s.send(&m).unwrap_err(),
        SmsError::Refused(Refusal::OptedOut)
    ));
    assert_eq!(r.fake.count(), 0);
}

#[test]
fn ordinary_messages_reach_the_hook_without_keyword() {
    let r = rig();
    let s = r.ready();
    let p = params(TO, "is the show tonight?");
    let good = sig::sign(SECRET, URL, &p);
    let wh = Webhook {
        url: URL,
        params: &p,
        signature: Some(&good),
    };
    let h = s
        .inbound(&|m| sig::tag_with(SECRET, m), &wh, |i| {
            if i.keyword.is_none() {
                Ok(())
            } else {
                Err("kw".into())
            }
        })
        .unwrap();
    assert_eq!(h.hook, HookOutcome::Ok);
    s.send(&msg("not-opted-out")).unwrap();
}
