//! V2-07d `Bearer lilith-secret-ref:<name>`: the vault holds the raw token, the wire gets
//! `Bearer <token>`; every other text around a ref is refused (typed), audited, unsent.

use lilith_sdk::caps::{EgressPort, HttpRequest, DENIED_ACTION};

use super::super::{Fx, NOTES, URL};
use super::{rows, scoped, Mock, FAKE};
use crate::plugins::ports::RefDenied;

fn auth(value: &str) -> HttpRequest {
    let mut r = HttpRequest::get("notes:fetch", URL);
    r.headers.push(("Authorization".into(), value.into()));
    r
}

fn fx_with(value: &str) -> Fx {
    let fx = Fx::new(NOTES);
    fx.host
        .secrets
        .0
        .put("notes_api_token", value.as_bytes())
        .unwrap();
    fx
}

#[tokio::test]
async fn bearer_ref_reaches_the_wire_as_bearer_plus_raw_token() {
    let fx = fx_with(FAKE);
    let wire = Mock::default();
    let se = scoped(&fx, &wire);
    let resp = se
        .send(auth("Bearer lilith-secret-ref:notes_api_token"))
        .await;
    assert_eq!(resp.unwrap().status, 200);
    let seen = wire.0.lock().unwrap();
    let s = &seen[0].secrets()[0];
    assert_eq!(s.header(), "authorization");
    assert_eq!(s.expose(), format!("Bearer {FAKE}"));
    assert!(
        seen[0].headers.is_empty(),
        "the ref header never rides as plain text"
    );
    let d = format!("{:?}", seen[0]);
    assert!(d.contains("Bearer lilith-secret-ref:notes_api_token") && !d.contains(FAKE));
    assert!(rows(&fx).is_empty());
}

#[tokio::test]
async fn any_other_text_around_a_ref_is_refused_audited_and_unsent() {
    let fx = fx_with(FAKE);
    let wire = Mock::default();
    let se = scoped(&fx, &wire);
    let bad = [
        "Basic lilith-secret-ref:notes_api_token",
        "Bearer  lilith-secret-ref:notes_api_token",
        "bearer lilith-secret-ref:notes_api_token",
        "xBearer lilith-secret-ref:notes_api_token",
        "Bearer lilith-secret-ref:notes_api_token trailing",
        "lilith-secret-ref:notes_api_token;x",
        "token=lilith-secret-ref:notes_api_token",
    ];
    for v in bad {
        let got = se.resolve(auth(v)).err();
        assert_eq!(
            got,
            Some(RefDenied::Malformed("<in authorization>".into())),
            "{v}"
        );
        let err = se.send(auth(v)).await.unwrap_err();
        assert!(err.starts_with("denied: ") && !err.contains(FAKE), "{err}");
    }
    assert!(wire.0.lock().unwrap().is_empty(), "nothing left");
    let r = rows(&fx);
    assert_eq!(r.len(), bad.len() * 2);
    assert!(r
        .iter()
        .all(|x| x.1 == DENIED_ACTION && x.2 == "secret-ref:<in authorization>"));
    assert!(!format!("{r:?}").contains(FAKE));
}

#[tokio::test]
async fn a_stored_bearer_value_is_unusable_never_doubled() {
    let fx = fx_with(&format!("Bearer {FAKE}"));
    let wire = Mock::default();
    let se = scoped(&fx, &wire);
    let got = se
        .resolve(auth("Bearer lilith-secret-ref:notes_api_token"))
        .err();
    assert_eq!(got, Some(RefDenied::Unusable("notes_api_token".into())));
    let ok = se.send(auth("lilith-secret-ref:notes_api_token")).await;
    assert_eq!(ok.unwrap().status, 200, "the whole-value form still works");
    assert_eq!(wire.0.lock().unwrap().len(), 1);
}
