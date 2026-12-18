use super::*;
use crate::replay::{fixture_path, record};
use crate::transport::Response;

const SECRET: &str = "nocturne-fake refresh/99";

fn form() -> SecretForm {
    SecretForm::new()
        .plain("grant_type", "refresh_token")
        .secret("refresh_token", "nocturne_refresh", SECRET)
        .plain("client_id", "nocturne app&1")
}

#[test]
fn encode_puts_the_value_in_place_urlencoded() {
    let body = form().encode();
    let want = "grant_type=refresh_token&refresh_token=nocturne-fake+refresh%2F99\
&client_id=nocturne+app%261";
    assert_eq!(std::str::from_utf8(&body).unwrap(), want);
}

#[test]
fn debug_shows_the_ref_never_the_value() {
    let req = Request::get("cap", "https://nocturne.example/t").secret_form(Method::POST, form());
    let dbg = format!("{req:?}");
    assert!(!dbg.contains("nocturne-fake"), "{dbg}");
    assert!(dbg.contains("lilith-secret-ref:nocturne_refresh"), "{dbg}");
    assert!(dbg.contains("application/x-www-form-urlencoded"), "{dbg}");
    assert_eq!(req.method, Method::POST);
    assert!(req.body.is_none());
}

#[test]
fn redirects_drop_the_form() {
    let mut a = Request::get("cap", "https://a.example/").secret_form(Method::POST, form());
    a.drop_secrets();
    assert!(a.form().is_none(), "cross-host hop loses the secret form");
    let mut b = Request::get("cap", "https://a.example/").secret_form(Method::POST, form());
    b.drop_body();
    assert!(
        b.form().is_none() && b.body.is_none(),
        "303 to GET sends no body"
    );
}

#[test]
fn recorder_scrubs_an_echoed_form_secret() {
    let dir = tempfile::tempdir().unwrap();
    let url = "https://nocturne.example/token";
    let req = Request::get("cap", url).secret_form(Method::POST, form());
    let resp = Response {
        status: 400,
        url: url.into(),
        headers: vec![("x-echo".into(), SECRET.into())],
        body: format!("{{\"got\":\"{SECRET}\"}}").into_bytes(),
    };
    record(dir.path(), &req, &resp).unwrap();
    let saved = std::fs::read_to_string(fixture_path(dir.path(), "POST", url)).unwrap();
    assert!(!saved.contains("nocturne-fake"), "{saved}");
    assert_eq!(
        saved.matches("lilith-secret-ref:nocturne_refresh").count(),
        2
    );
}
