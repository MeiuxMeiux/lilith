//! DS-16 busy time on recorded fixtures: freebusy minus our own events, token refresh
//! (expiry and 401), a revoked grant, health for the banner.

mod google_kit;
use google_kit::*;

use std::sync::Arc;

use lilith_plugin_calendar::google::{ConnectState, Google, API};
use lilith_plugin_calendar::{CalendarProvider, Health, Span, STALE_MS};

fn provider(r: &Rig, fx: Fx, v: Vault) -> (Google, Arc<Fx>) {
    let fx = Arc::new(fx);
    let g = Google {
        cal: r.cal.clone(),
        wire: fx.clone(),
        keep: Arc::new(v),
    };
    (g, fx)
}

#[test]
fn busy_is_freebusy_minus_our_events() {
    let (r, fx, v) = connected();
    let fb = format!("{API}/freeBusy");
    fx.on("POST", &events_url(), 200, "event.json");
    fx.on("POST", &fb, 200, "freebusy.json");
    let (g, fx) = provider(&r, fx, v);
    g.upsert(&gig("req-4")).unwrap();
    let range = Span::new(NOW, NOW + 14 * DAY).unwrap();
    let other = Span::new(NOW + 3 * DAY + 13 * HOUR, NOW + 3 * DAY + 16 * HOUR).unwrap();
    assert_eq!(g.busy(range).unwrap(), vec![other]);
    let body = fx.last().json.unwrap();
    assert!(
        body.contains("\"primary\"") && body.contains("2026-11-21T10:00:00Z"),
        "{body}"
    );
    assert_eq!(g.health(), Health::Ok { last_good_ms: NOW });
    r.advance(STALE_MS + 1);
    assert!(matches!(g.health(), Health::Stale { .. }));
}

#[test]
fn unreadable_calendar_fails_without_blocking() {
    let (r, fx, v) = connected();
    fx.on(
        "POST",
        &format!("{API}/freeBusy"),
        200,
        "freebusy_error.json",
    );
    let (g, _fx) = provider(&r, fx, v);
    assert!(g.busy(Span::new(NOW, NOW + DAY).unwrap()).is_err());
    assert!(matches!(g.health(), Health::Failing { .. }));
}

#[test]
fn access_token_refreshes_and_a_revoked_grant_asks_to_reconnect() {
    let (r, fx, v) = connected();
    let fb = format!("{API}/freeBusy");
    fx.only("POST", TOKEN, 200, "token_refresh.json");
    fx.on("POST", &fb, 401, "error_401.json");
    fx.on("POST", &fb, 200, "freebusy.json");
    let (g, fx) = provider(&r, fx, v);
    let range = Span::new(NOW, NOW + DAY).unwrap();
    g.busy(range).unwrap();
    assert_eq!(fx.count("POST", TOKEN), 2, "exchange + refresh on the 401");
    r.advance(2 * HOUR);
    g.busy(range).unwrap();
    assert_eq!(fx.count("POST", TOKEN), 3, "refresh when expired");
    let (r, fx, v) = connected();
    fx.only("POST", TOKEN, 400, "invalid_grant.json");
    r.advance(2 * HOUR);
    let (g, _fx) = provider(&r, fx, v);
    assert!(g.busy(range).is_err());
    let ConnectState::Error { error } = r.cal.google_state().unwrap() else {
        panic!()
    };
    assert!(error.contains("connect again"), "{error}");
}

#[test]
fn not_connected_is_off() {
    let r = rig();
    let (g, _fx) = provider(&r, Fx::default(), Vault::default());
    assert_eq!(g.health(), Health::Off);
    assert!(g.busy(Span::new(NOW, NOW + DAY).unwrap()).is_err());
}
