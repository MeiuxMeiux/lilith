//! M8-04a: double opt-in, broadcast selection, token unsubscribe, export.

use crate::common;

use common::{Fx, MemSealer, NOW};
use mail::hooks::suppress::{suppress, Reason};
use mail::lists::{ListError, Lists, Source, Subscribed};

const A: &str = "reader@nocturne.example";
const B: &str = "Night.Owl@Nocturne.example";
const BASE: &str = "https://nocturne.example/p/mail";
const FORM: (Source, Option<&str>) = (Source::Form, Some("203.0.113.7"));

fn pending(l: &Lists<'_>, fx: &Fx, email: &str) -> (i64, i64, String) {
    match l.subscribe(&fx.ctx(), "news", email, FORM, NOW).unwrap() {
        Subscribed::Pending {
            sub_id,
            list_id,
            token,
        } => (sub_id, list_id, token),
        other => panic!("expected pending, got {other:?}"),
    }
}

fn setup(s: &MemSealer) -> (Fx, Lists<'_>) {
    let fx = Fx::new();
    let l = Lists::new(s);
    l.ensure_list(&fx.ctx(), "news", "Nocturne news", NOW)
        .unwrap();
    (fx, l)
}

fn emails(l: &Lists<'_>, fx: &Fx) -> Vec<String> {
    let r = l.recipients(&fx.ctx(), "news", BASE).unwrap();
    r.into_iter().map(|r| r.email).collect()
}

#[test]
fn unconfirmed_never_selected_confirmed_is() {
    let s = MemSealer::new();
    let (fx, l) = setup(&s);
    let (_, _, tok_a) = pending(&l, &fx, A);
    pending(&l, &fx, B);
    assert!(
        emails(&l, &fx).is_empty(),
        "pending rows are never selected"
    );
    l.confirm(&fx.ctx(), &tok_a, None, NOW + 1).unwrap();
    assert_eq!(emails(&l, &fx), vec![A.to_string()]);
    // Same address again (different case) dedupes onto the same confirmed row.
    let again = l.subscribe(&fx.ctx(), "news", " READER@nocturne.example", FORM, NOW);
    assert!(matches!(
        again.unwrap(),
        Subscribed::AlreadyConfirmed { .. }
    ));
}

#[test]
fn suppression_wins_over_subscription() {
    let s = MemSealer::new();
    let (fx, l) = setup(&s);
    let (_, _, tok) = pending(&l, &fx, A);
    l.confirm(&fx.ctx(), &tok, None, NOW).unwrap();
    suppress(&fx.ctx(), &s, A, Reason::Complaint, None, NOW).unwrap();
    assert!(emails(&l, &fx).is_empty());
}

#[test]
fn expired_and_reused_optin_tokens_refused() {
    let s = MemSealer::new();
    let (fx, l) = setup(&s);
    let short = Lists::new(&s).with_ttl(10);
    let (_, _, old) = pending(&short, &fx, A);
    let e = l.confirm(&fx.ctx(), &old, None, NOW + 10).unwrap_err();
    assert!(matches!(e, ListError::Expired), "{e:?}");
    // A new subscribe replaces the token: the old one is now unknown.
    let (_, _, tok) = pending(&l, &fx, A);
    assert!(matches!(
        l.confirm(&fx.ctx(), &old, None, NOW),
        Err(ListError::BadToken)
    ));
    l.confirm(&fx.ctx(), &tok, None, NOW + 1).unwrap();
    let e = l.confirm(&fx.ctx(), &tok, None, NOW + 2).unwrap_err();
    assert!(matches!(e, ListError::Used), "{e:?}");
    let e = l.confirm(&fx.ctx(), "not-a-token", None, NOW).unwrap_err();
    assert!(matches!(e, ListError::BadToken));
}

#[test]
fn unsubscribe_without_session_twice_is_noop() {
    let s = MemSealer::new();
    let (fx, l) = setup(&s);
    let (sub, list, tok) = pending(&l, &fx, A);
    l.confirm(&fx.ctx(), &tok, None, NOW).unwrap();
    let r = l.recipients(&fx.ctx(), "news", BASE).unwrap();
    let h = &r[0].headers;
    assert_eq!(
        h[1],
        ("List-Unsubscribe-Post", "List-Unsubscribe=One-Click".into())
    );
    let url = h[0].1.trim_start_matches('<').trim_end_matches('>');
    let signed = url.rsplit('/').next().unwrap().to_string();
    assert!(url.starts_with("https://nocturne.example/p/mail/lists/unsubscribe/"));
    assert_eq!(signed, l.unsubscribe_token(sub, list));

    let one = (Source::OneClick, None);
    assert!(l.unsubscribe(&fx.ctx(), &signed, one, NOW + 5).unwrap());
    let consent = |fx: &Fx| -> Vec<(String,)> {
        let q = "SELECT action FROM mail_consent ORDER BY id";
        fx.store.read(|c| c.all(q, [])).unwrap()
    };
    let before = consent(&fx);
    assert!(!l.unsubscribe(&fx.ctx(), &signed, one, NOW + 6).unwrap());
    assert_eq!(consent(&fx), before, "second unsubscribe wrote nothing");
    assert!(emails(&l, &fx).is_empty());
    let actions: Vec<_> = before.into_iter().map(|r| r.0).collect();
    assert_eq!(actions, ["subscribe", "confirm", "unsubscribe"]);
    // The subscriber row survives (never deleted).
    let n: Vec<(i64,)> = fx
        .store
        .read(|c| c.all("SELECT count(*) FROM mail_subscribers", []))
        .unwrap();
    assert_eq!(n[0].0, 1);
}
