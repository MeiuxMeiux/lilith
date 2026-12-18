//! DS-16 OAuth on recorded fixtures: state + PKCE (S256), single-use and 10-minute
//! starts, both scopes required, tokens only in the vault (the database file never holds
//! one), and the four connect screen states.

mod google_kit;
use google_kit::*;

use lilith_plugin_calendar::google::*;

fn form<'a>(c: &'a lilith_plugin_calendar::google::Call, k: &str) -> &'a Val {
    &c.form.iter().find(|(n, _)| *n == k).unwrap().1
}

#[test]
fn begin_and_finish_keep_tokens_in_the_vault_only() {
    let r = rig();
    assert_eq!(r.cal.google_state().unwrap(), ConnectState::NotConnected);
    let (fx, v) = (Fx::default(), Vault::default());
    fx.on("POST", TOKEN, 200, "token_exchange.json");
    let s = r.cal.google_begin(CLIENT, REDIRECT, false).unwrap();
    assert!(s
        .url
        .starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
    for p in [
        "code_challenge_method=S256",
        "access_type=offline",
        "response_type=code",
    ] {
        assert!(s.url.contains(p), "{p}");
    }
    let scope = "scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcalendar.freebusy%20\
https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcalendar.events&";
    assert!(s.url.contains(scope), "exactly the two scopes");
    assert_eq!(state_of(&s.url), s.state);
    assert_eq!(s.state.len(), 43);
    r.cal
        .google_finish(&s.state, Some("4/code"), None, &fx, &v)
        .unwrap();
    let call = fx.last();
    assert_eq!(
        form(&call, "client_secret"),
        &Val::Secret(CLIENT_SECRET_NAME)
    );
    let Val::Plain(verifier) = form(&call, "code_verifier") else {
        panic!()
    };
    let ch = format!("code_challenge={}&", challenge(verifier));
    assert!(s.url.contains(&ch), "the verifier answers the challenge");
    let kept = v.0.lock().unwrap().clone();
    assert_eq!(kept[REFRESH_NAME], "1//nocturne-fixture-refresh");
    assert_eq!(kept[ACCESS_NAME], "ya29.nocturne-fixture-access");
    let connected = ConnectState::Connected {
        calendar: "primary".into(),
    };
    assert_eq!(r.cal.google_state().unwrap(), connected);
    drop(r.store);
    let mut db = Vec::new();
    for f in std::fs::read_dir(r.dir.path()).unwrap() {
        db.extend(std::fs::read(f.unwrap().path()).unwrap()); // main file + WAL
    }
    let has = |n: &[u8]| db.windows(n.len()).any(|w| w == n);
    assert!(!has(b"nocturne-fixture"), "no token in the database");
    assert!(has(REFRESH_NAME.as_bytes()), "the database keeps the name");
}

#[test]
fn state_is_single_use_and_short_lived() {
    let (r, fx, v) = connected();
    assert!(r
        .cal
        .google_finish("forged", Some("c"), None, &fx, &v)
        .is_err());
    let s = r.cal.google_begin(CLIENT, REDIRECT, false).unwrap();
    r.cal
        .google_finish(&s.state, Some("c"), None, &fx, &v)
        .unwrap();
    assert!(
        r.cal
            .google_finish(&s.state, Some("c"), None, &fx, &v)
            .is_err(),
        "replay"
    );
    let late = r.cal.google_begin(CLIENT, REDIRECT, false).unwrap();
    r.advance(11 * 60_000);
    assert!(r
        .cal
        .google_finish(&late.state, Some("c"), None, &fx, &v)
        .is_err());
    assert!(matches!(
        r.cal.google_state().unwrap(),
        ConnectState::Error { .. }
    ));
    assert!(r
        .cal
        .google_begin(CLIENT, "http://nocturne.example/cb", false)
        .is_err());
}

#[test]
fn refusal_and_narrow_grant_are_errors_without_tokens() {
    let r = rig();
    let (fx, v) = (Fx::default(), Vault::default());
    let s = r.cal.google_begin(CLIENT, REDIRECT, false).unwrap();
    let denied = Some("access_denied");
    assert!(r
        .cal
        .google_finish(&s.state, None, denied, &fx, &v)
        .is_err());
    let ConnectState::Error { error } = r.cal.google_state().unwrap() else {
        panic!()
    };
    assert!(error.contains("did not grant"), "{error}");
    fx.on("POST", TOKEN, 200, "token_narrow.json");
    let s = r.cal.google_begin(CLIENT, REDIRECT, false).unwrap();
    assert!(r
        .cal
        .google_finish(&s.state, Some("c"), None, &fx, &v)
        .is_err());
    assert!(
        v.0.lock().unwrap().is_empty(),
        "nothing kept on a narrow grant"
    );
    let ConnectState::Error { error } = r.cal.google_state().unwrap() else {
        panic!()
    };
    assert!(error.contains("both calendar permissions"), "{error}");
}

#[test]
fn test_user_state_shows_when_the_grant_lapses() {
    let r = rig();
    let (fx, v) = (Fx::default(), Vault::default());
    fx.on("POST", TOKEN, 200, "token_exchange.json");
    let s = r.cal.google_begin(CLIENT, REDIRECT, true).unwrap();
    r.cal
        .google_finish(&s.state, Some("c"), None, &fx, &v)
        .unwrap();
    r.cal
        .google_choose("bookings@group.calendar.google.com")
        .unwrap();
    let want = ConnectState::TestUser {
        calendar: "bookings@group.calendar.google.com".into(),
        lapses_ms: NOW + 7 * DAY,
    };
    assert_eq!(r.cal.google_state().unwrap(), want);
    assert!(r.cal.google_choose("two words").is_err());
    assert!(r.cal.google_choose("").is_err());
    r.cal.google_disconnect().unwrap();
    assert_eq!(r.cal.google_state().unwrap(), ConnectState::NotConnected);
}
