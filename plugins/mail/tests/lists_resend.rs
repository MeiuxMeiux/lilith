//! OH-34: a still-pending address is mailed a confirm at most once per 10 minutes and
//! three times a day; a confirmed, unknown or never-seen address is never held.

use crate::common;

use common::{Fx, MemSealer, NOW};
use mail::lists::{Lists, Source};

const A: &str = "reader@nocturne.example";
const FORM: (Source, Option<&str>) = (Source::Form, Some("203.0.113.7"));
const MIN: i64 = 60_000;

fn setup(s: &MemSealer) -> (Fx, Lists<'_>) {
    let fx = Fx::new();
    let l = Lists::new(s);
    l.ensure_list(&fx.ctx(), "news", "Nocturne news", NOW)
        .unwrap();
    (fx, l)
}

#[test]
fn ten_minute_window_then_three_a_day() {
    let s = MemSealer::new();
    let (fx, l) = setup(&s);
    let held = |at| l.resend_held(&fx.ctx(), "news", A, at).unwrap();
    assert!(!held(NOW), "never seen: free");
    l.subscribe(&fx.ctx(), "news", A, FORM, NOW).unwrap();
    assert!(held(NOW + MIN), "inside ten minutes");
    assert!(held(NOW + 9 * MIN));
    assert!(!held(NOW + 11 * MIN), "window passed");
    l.subscribe(&fx.ctx(), "news", A, FORM, NOW + 11 * MIN)
        .unwrap();
    l.subscribe(&fx.ctx(), "news", A, FORM, NOW + 22 * MIN)
        .unwrap();
    assert!(held(NOW + 40 * MIN), "three today");
    assert!(held(NOW + 23 * 60 * MIN), "still the same day window");
    assert!(!held(NOW + 25 * 60 * MIN), "a day later: free again");
}

#[test]
fn confirmed_unknown_list_and_bad_address_are_never_held() {
    let s = MemSealer::new();
    let (fx, l) = setup(&s);
    let ctx = fx.ctx();
    let Ok(mail::lists::Subscribed::Pending { token, .. }) =
        l.subscribe(&ctx, "news", A, FORM, NOW)
    else {
        panic!("pending");
    };
    l.confirm(&ctx, &token, None, NOW + MIN).unwrap();
    assert!(!l.resend_held(&ctx, "news", A, NOW + 2 * MIN).unwrap());
    assert!(!l.resend_held(&ctx, "ghost", A, NOW + 2 * MIN).unwrap());
    assert!(!l.resend_held(&ctx, "news", "not an address", NOW).unwrap());
}
