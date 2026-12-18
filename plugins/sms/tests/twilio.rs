//! MSG-01: the Twilio provider on recorded answers (tests/fixtures/twilio, no network): the
//! request shape (form, endpoint, capability, secret ref only), label and account pinning,
//! and every answer class mapped. The port stands in for the host's egress.

use lilith_plugin_sms::twilio::{outcome, request, Sender};
use lilith_plugin_sms::{Call, ProviderError, SmsProvider, TwilioProvider};
use lilith_sdk::caps::{EgressPort, HttpFuture, HttpRequest, HttpResponse};
use std::sync::{Arc, Mutex};

const AC: &str = "ACaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const MG: &str = "MGbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const LABEL: &str = "lilith:ddb:booking";

/// Answers every request with one recorded fixture and keeps the requests.
struct Replay(u16, &'static str, Mutex<Vec<HttpRequest>>);

/// A recorded answer: `status` with the body of tests/fixtures/twilio/<name>.json.
fn answer(status: u16, name: &str) -> HttpResponse {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/twilio");
    let body = std::fs::read(format!("{dir}/{name}.json")).unwrap();
    HttpResponse {
        status,
        headers: vec![],
        body,
    }
}

impl EgressPort for Replay {
    fn send(&self, req: HttpRequest) -> HttpFuture<'_> {
        self.2.lock().unwrap().push(req);
        let r = answer(self.0, self.1);
        Box::pin(async move { Ok(r) })
    }
}

fn provider(
    status: u16,
    fixture: &'static str,
) -> (TwilioProvider, Arc<Replay>, tokio::runtime::Runtime) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let port = Arc::new(Replay(status, fixture, Mutex::default()));
    let p = TwilioProvider::new(AC, "sms-twilio-auth", port.clone(), rt.handle().clone()).unwrap();
    (p.sender(LABEL, MG).unwrap(), port, rt)
}

fn call<'a>(label: &'a str, to: &'a str) -> Call<'a> {
    Call {
        account: AC,
        label,
        to,
        body: "Your seat is held & paid",
    }
}

#[test]
fn sends_a_form_under_the_sms_capability_with_a_secret_ref() {
    let (p, port, _rt) = provider(201, "sent");
    assert_eq!(
        p.send(&call(LABEL, "+15005550006")).unwrap(),
        "SMcccccccccccccccccccccccccccccccc"
    );
    let reqs = port.2.lock().unwrap();
    let r = &reqs[0];
    assert_eq!(
        (r.method.as_str(), r.capability.as_str()),
        ("POST", "sms:send")
    );
    assert_eq!(
        r.url,
        format!("https://api.twilio.com/2010-04-01/Accounts/{AC}/Messages.json")
    );
    let auth = r.headers.iter().find(|h| h.0 == "Authorization").unwrap();
    assert_eq!(auth.1, "lilith-secret-ref:sms-twilio-auth");
    let body = String::from_utf8(r.body.clone().unwrap()).unwrap();
    assert_eq!(
        body,
        format!("To=%2B15005550006&Body=Your+seat+is+held+%26+paid&MessagingServiceSid={MG}")
    );
    let from = request(
        AC,
        "s",
        &Sender::From("+15005550001".into()),
        "+15005550006",
        "hi",
    );
    let body = String::from_utf8(from.body.unwrap()).unwrap();
    assert!(body.ends_with("&From=%2B15005550001"), "{body}");
}

#[test]
fn refuses_before_egress_off_label_off_account_or_bad_number() {
    let (p, port, _rt) = provider(201, "sent");
    let other = Call {
        account: "ACdddddddddddddddddddddddddddddddd",
        ..call(LABEL, "+15005550006")
    };
    assert_eq!(p.send(&other), Err(ProviderError::AccountMismatch));
    let e = p.send(&call("lilith:ddb:other", "+15005550006"));
    assert_eq!(e, Err(ProviderError::Unlabelled("lilith:ddb:other".into())));
    assert!(p.send(&call(LABEL, "5005550006")).is_err());
    assert!(port.2.lock().unwrap().is_empty(), "nothing reached egress");
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let port: Arc<Replay> = Arc::new(Replay(201, "sent", Mutex::default()));
    for (ac, secret) in [("AC12", "s"), (AC, ""), (AC, "a b"), (MG, "s")] {
        assert!(
            TwilioProvider::new(ac, secret, port.clone(), rt.handle().clone()).is_none(),
            "{ac}"
        );
    }
    let p = TwilioProvider::new(AC, "s", port, rt.handle().clone()).unwrap();
    assert!(p.sender(LABEL, "MG12").is_none());
    for bad in ["MG12", "+1", "15005550001", "+1500555000x"] {
        assert!(Sender::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn every_answer_class_is_named() {
    for (status, fixture, want) in [
        (400, "bad_to", "twilio 400 21211: Invalid 'To' Phone Number"),
        (
            400,
            "stopped",
            "twilio 400 21610: Attempt to send to unsubscribed recipient",
        ),
        (401, "auth", "twilio 401 20003: Authenticate"),
        (429, "busy", "twilio 429 20429: Too Many Requests"),
    ] {
        let (p, _, _rt) = provider(status, fixture);
        match p.send(&call(LABEL, "+15005550006")) {
            Err(ProviderError::Failed(m)) => assert!(m.starts_with(want), "{m}"),
            other => panic!("{fixture}: {other:?}"),
        }
    }
    let r = answer(201, "sent");
    let other = "ACdddddddddddddddddddddddddddddddd";
    assert_eq!(outcome(other, &r), Err(ProviderError::AccountMismatch));
    let r = HttpResponse {
        status: 201,
        headers: vec![],
        body: b"{}".to_vec(),
    };
    assert!(matches!(outcome(AC, &r), Err(ProviderError::Failed(_))));
}
