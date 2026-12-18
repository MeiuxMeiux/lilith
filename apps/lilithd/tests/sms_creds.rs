//! MSG-02a credential modes (`--features sms`): off (default) and house wire no provider;
//! byo is ready only with an `AC…` account, an `MG…`/E.164 sender and the vault key set,
//! and then sends any label of the product from the one sender, with only a secret ref
//! for `Authorization` (recorded fixture, no network).
#![cfg(feature = "sms")]

use std::sync::{Arc, Mutex};

use lilith_plugin_sms::Call;
use lilith_sdk::caps::{EgressPort, HttpFuture, HttpRequest, HttpResponse};
use lilithd::wire::sms::creds::{plan, provider, Mode, BASIC};

const AC: &str = "ACaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const MG: &str = "MGbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn byo(account: &str, sender: &str) -> String {
    serde_json::json!({"credentials": "byo", "account": account, "sender": sender}).to_string()
}

/// Answers with the recorded `sent` fixture and keeps the requests.
struct Replay(Mutex<Vec<HttpRequest>>);

impl EgressPort for Replay {
    fn send(&self, req: HttpRequest) -> HttpFuture<'_> {
        self.0.lock().unwrap().push(req);
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../plugins/sms/tests/fixtures"
        );
        let body = std::fs::read(format!("{dir}/twilio/sent.json")).unwrap();
        Box::pin(async move {
            Ok(HttpResponse {
                status: 201,
                headers: vec![],
                body,
            })
        })
    }
}

#[test]
fn off_is_the_default_and_house_waits_on_the_keeper() {
    for s in [
        None,
        Some("{}"),
        Some(r#"{"credentials":"bogus"}"#),
        Some("not json"),
    ] {
        let p = plan(s, true);
        assert_eq!(p.mode, Mode::Off, "{s:?}");
        assert!(!p.ready());
    }
    let house = plan(Some(r#"{"credentials":"house"}"#), true);
    assert_eq!(house.mode, Mode::House);
    assert!(!house.ready() && house.missing[0].contains("keeper"));
    let egress: Arc<dyn EgressPort> = Arc::new(Replay(Mutex::default()));
    assert!(provider(house, egress).is_none());
}

#[test]
fn byo_lists_every_gap_in_plain_words() {
    let p = plan(Some(&byo("AC123", "555")), false);
    assert_eq!(p.mode, Mode::Byo);
    assert_eq!(p.missing.len(), 3, "{:?}", p.missing);
    assert!(p.missing[2].contains(BASIC));
    assert_eq!(plan(Some(&byo(AC, MG)), false).missing.len(), 1);
    assert!(plan(Some(&byo(AC, "+15005550001")), true).ready());
    assert!(plan(Some(&byo(AC, MG)), true).ready());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn byo_sends_any_label_from_the_one_sender_with_a_secret_ref() {
    let port = Arc::new(Replay(Mutex::default()));
    let p = provider(plan(Some(&byo(AC, MG)), true), port.clone()).expect("ready");
    assert_eq!(p.account(), AC);
    for label in ["lilith:nocturne:alerts", "lilith:nocturne:booking"] {
        let call = Call {
            account: AC,
            label,
            to: "+15005550006",
            body: "Your hold ends Friday",
        };
        let sid = tokio::task::block_in_place(|| p.send(&call)).unwrap();
        assert!(sid.starts_with("SM"), "{sid}");
    }
    let reqs = port.0.lock().unwrap();
    assert_eq!(reqs.len(), 2);
    for r in reqs.iter() {
        assert_eq!(r.capability, "sms:send");
        let auth = r.headers.iter().find(|h| h.0 == "Authorization").unwrap();
        assert_eq!(auth.1, format!("lilith-secret-ref:{BASIC}"));
        let body = String::from_utf8(r.body.clone().unwrap()).unwrap();
        assert!(
            body.ends_with(&format!("MessagingServiceSid={MG}")),
            "{body}"
        );
    }
}

/// MSG-02 grant: the manifest names the Basic secret and `sms:send` -> api.twilio.com, and
/// the host registry carries that capability for that host only.
#[test]
fn the_manifest_grants_basic_and_the_registry_allows_twilio_only() {
    use lilith_sdk::{Manifest, Plugin};
    let (m, _) = Manifest::parse(lilith_plugin_sms::SmsPlugin.manifest()).unwrap();
    assert!(m.secrets.iter().any(|s| s == BASIC), "{:?}", m.secrets);
    assert_eq!(
        m.egress.get("sms:send").map(Vec::as_slice),
        Some(&["api.twilio.com".to_string()][..])
    );
    let reg = lilithd::wire::egress_registry();
    let cap = reg
        .get(lilith_plugin_sms::SCOPE)
        .expect("sms:send registered");
    assert!(cap.allows("api.twilio.com", 443, false));
    assert!(!cap.allows("api.twilio.com.evil.example", 443, false));
    assert!(!cap.allows("nocturne.example", 443, false));
}
