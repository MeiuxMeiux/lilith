//! DS-43: the google Wire over host egress. Form secrets and the bearer are swapped in from
//! the vault by granted name (checked on the built request: replay never reads bodies);
//! a recorded fixture answers the call; an ungranted name or a ref smuggled in a plain
//! value is refused and audited before anything leaves. Replay only, no network.
#![cfg(feature = "calendar")]

mod calendar_google_kit;
use crate::rig;

use calendar_google_kit::{denials, grant, kit, refresh_call, CLIENT};
use lilith_egress::replay::save;
use lilith_egress::Response;
use lilith_plugin_calendar::google::{
    Call, Val, Wire, ACCESS_NAME, CLIENT_SECRET_NAME, REFRESH_NAME, TOKEN_URL,
};
use lilith_plugin_calendar::FetchFail;
use lilithd::wire::calendar::GoogleWire;

#[test]
fn refresh_form_carries_vault_values_and_replays() {
    let k = kit();
    let (_p, host) = k.wiring.get().unwrap();
    let grant = grant(&k);
    let req = GoogleWire::request(&refresh_call(REFRESH_NAME), host, &grant).unwrap();
    let body = req.form().unwrap().encode();
    let body = std::str::from_utf8(&body).unwrap();
    assert!(
        body.contains("refresh_token=nocturne-fake-refresh%2F7d"),
        "{body}"
    );
    assert!(body.contains(&format!("client_secret={CLIENT}")), "{body}");
    let dbg = format!("{req:?}");
    assert!(!dbg.contains("nocturne-fake"), "{dbg}");

    let fx = k.r.dir.path().join("fixtures");
    let answer = br#"{"access_token":"lilith-secret-ref:x","expires_in":3599}"#.to_vec();
    let resp = Response {
        status: 200,
        url: TOKEN_URL.into(),
        headers: vec![],
        body: answer,
    };
    save(&fx, "POST", &resp).unwrap();
    let (status, got) = GoogleWire(k.wiring.clone())
        .send(&refresh_call(REFRESH_NAME))
        .unwrap();
    assert_eq!((status, got), (200, resp.body));
}

#[test]
fn bearer_api_call_uses_the_access_token() {
    let k = kit();
    let (_p, host) = k.wiring.get().unwrap();
    let grant = grant(&k);
    let url = "https://www.googleapis.com/calendar/v3/freeBusy";
    let call = Call {
        method: "POST",
        url: url.into(),
        bearer: Some(ACCESS_NAME),
        form: vec![],
        json: Some("{\"items\":[{\"id\":\"primary\"}]}".into()),
    };
    let req = GoogleWire::request(&call, host, &grant).unwrap();
    let s = &req.secrets()[0];
    assert_eq!(
        (s.header(), s.expose()),
        ("authorization", "Bearer nocturne-fake-access-1")
    );
    let resp = Response {
        status: 200,
        url: url.into(),
        headers: vec![],
        body: b"{}".to_vec(),
    };
    save(&k.r.dir.path().join("fixtures"), "POST", &resp).unwrap();
    assert_eq!(GoogleWire(k.wiring.clone()).send(&call).unwrap().0, 200);
}

#[test]
fn unnamed_or_smuggled_secrets_are_denied_and_audited() {
    let k = kit();
    let fx = k.r.dir.path().join("fixtures");
    let resp = Response {
        status: 200,
        url: TOKEN_URL.into(),
        headers: vec![],
        body: b"{}".to_vec(),
    };
    save(&fx, "POST", &resp).unwrap();
    let wire = GoogleWire(k.wiring.clone());
    let before = denials(&k);
    // Set in the vault, but not in the calendar manifest: never swapped in.
    let (plugins, host) = k.wiring.get().unwrap();
    host.secrets
        .0
        .put("nocturne_mail_token", b"nocturne-fake-other")
        .unwrap();
    drop(plugins);
    let got = wire.send(&refresh_call("nocturne_mail_token"));
    assert!(matches!(got, Err(FetchFail::Blocked)), "{got:?}");
    let mut smuggle = refresh_call(REFRESH_NAME);
    smuggle.form[2].1 = Val::Plain(format!("lilith-secret-ref:{CLIENT_SECRET_NAME}"));
    assert!(matches!(wire.send(&smuggle), Err(FetchFail::Blocked)));
    assert_eq!(denials(&k), before + 2);
}
