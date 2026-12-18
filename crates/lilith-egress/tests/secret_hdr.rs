//! V2-07c: vault header values never show up in Debug, errors or recorded fixtures.
//! Offline only: replay fixtures, a resolver that never answers, temp dirs.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lilith_egress::replay::record;
use lilith_egress::{
    Capability, Egress, Lookup, LookupFuture, Registry, Request, Response, ZeroCap,
};

const FAKE: &str = "nocturne-fake-egress-token-9c1d";
const MARK: &str = "lilith-secret-ref:notes_api_token";

fn req(cap: &str, url: &str) -> Request {
    Request::get(cap, url)
        .header("accept", "application/json")
        .secret_header("X-Api-Token", "notes_api_token", FAKE)
}

fn clean(what: &str, text: &str) {
    assert!(
        !text.contains(FAKE) && !text.contains("9c1d"),
        "{what} leaked: {text}"
    );
}

fn replay() -> Egress {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let hosts = ["api.nocturne.example", "cdn.nocturne.example"];
    let reg = Registry::new()
        .with(Capability::new("notes", &hosts))
        .with(Capability::new("tiny", &hosts).max_bytes(8));
    Egress::replay(reg, Arc::new(ZeroCap), dir)
}

#[test]
fn debug_of_a_request_shows_the_ref_not_the_value() {
    let r = req("notes", "https://api.nocturne.example/v1/status");
    let d = format!("{r:?} {r:#?}");
    clean("Debug", &d);
    assert!(d.contains(MARK) && d.contains("application/json"), "{d}");
    assert_eq!(r.secrets()[0].expose(), FAKE, "the wire still gets it");
}

#[test]
fn recorder_writes_the_ref_when_a_response_echoes_the_secret() {
    let tmp = tempfile::tempdir().expect("tmp");
    let r = req("notes", "https://api.nocturne.example/v1/echo");
    let resp = Response {
        status: 401,
        url: r.url.clone(),
        headers: vec![("www-authenticate".into(), format!("token={FAKE}"))],
        body: format!("{{\"bad_token\":\"{FAKE}\",\"again\":\"{FAKE}\"}}").into_bytes(),
    };
    let path = record(tmp.path(), &r, &resp).expect("record");
    let text = std::fs::read_to_string(&path).expect("read");
    clean("fixture", &text);
    assert_eq!(text.matches(MARK).count(), 3, "{text}");
    let back = lilith_egress::replay::load(tmp.path(), "GET", &r.url, 1 << 20).expect("load");
    assert_eq!(back.status, 401);
}

#[tokio::test]
async fn refusals_and_caps_carry_no_plaintext() {
    let eg = replay();
    let cases = [
        ("notes", "https://127.0.0.1/v1/status"),
        ("notes", "https://elsewhere.example/v1"),
        ("notes", "https://api.nocturne.example/v1/escape"),
        ("notes", "https://api.nocturne.example/v1/loop"),
        ("tiny", "https://api.nocturne.example/v1/status"),
        ("notes", "https://api.nocturne.example/never"),
    ];
    for (cap, url) in cases {
        let e = eg.send(req(cap, url)).await.expect_err(url);
        clean(url, &format!("{e} {e:?}"));
    }
}

/// A resolver that never answers: the request times out before any socket opens.
#[derive(Debug)]
struct Never;

impl Lookup for Never {
    fn lookup(&self, _host: &str) -> LookupFuture {
        Box::pin(std::future::pending())
    }
}

#[tokio::test]
async fn timeout_carries_no_plaintext() {
    let cap = Capability::new("notes", &["api.nocturne.example"]);
    let reg = Registry::new().with(cap.timeout(Duration::from_millis(50)));
    let eg = Egress::live_with(reg, Arc::new(ZeroCap), Arc::new(Never)).expect("client");
    let e = eg
        .send(req("notes", "https://api.nocturne.example/v1/status"))
        .await
        .expect_err("timeout");
    assert!(matches!(e, lilith_egress::EgressError::Timeout), "{e:?}");
    clean("timeout", &format!("{e} {e:?}"));
}

#[test]
fn bearer_ref_shows_the_ref_form_and_records_it() {
    let tmp = tempfile::tempdir().expect("tmp");
    let r = Request::get("notes", "https://api.nocturne.example/v1/echo").secret_bearer(
        "Authorization",
        "notes_api_token",
        FAKE,
    );
    assert_eq!(r.secrets()[0].expose(), format!("Bearer {FAKE}"), "wire");
    let d = format!("{r:?}");
    clean("Debug", &d);
    assert!(d.contains(&format!("Bearer {MARK}")), "{d}");
    let resp = Response {
        status: 401,
        url: r.url.clone(),
        headers: vec![("x-echo".into(), format!("Bearer {FAKE}"))],
        body: format!("{{\"bad\":\"{FAKE}\"}}").into_bytes(),
    };
    let text = std::fs::read_to_string(record(tmp.path(), &r, &resp).expect("rec")).unwrap();
    clean("fixture", &text);
    assert!(text.contains(&format!("x-echo: Bearer {MARK}")), "{text}");
    assert_eq!(text.matches(MARK).count(), 2, "{text}");
}
