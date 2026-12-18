//! M8-04a: signed link tokens (forgery refused) and export of own data.

use crate::common;

use common::{Fx, MemSealer, NOW};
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
fn forged_or_cross_install_tokens_refused() {
    let s = MemSealer::new();
    let (fx, l) = setup(&s);
    let (sub, list, tok) = pending(&l, &fx, A);
    l.confirm(&fx.ctx(), &tok, None, NOW).unwrap();
    let good = l.unsubscribe_token(sub, list);
    let other = MemSealer::new();
    let forged = Lists::new(&other).unsubscribe_token(sub, list);
    let tampered = good.replacen(&format!("{sub}."), &format!("{}.", sub + 1), 1);
    let padded = format!("0{good}");
    for bad in [forged, tampered, padded, "1.2".into(), String::new()] {
        let r = l.unsubscribe(&fx.ctx(), &bad, (Source::OneClick, None), NOW);
        assert!(matches!(r, Err(ListError::BadToken)), "{bad:?} -> {r:?}");
    }
    assert_eq!(emails(&l, &fx), vec![A.to_string()]);
}

#[test]
fn export_by_signed_link_has_own_lists_and_consent() {
    let s = MemSealer::new();
    let (fx, l) = setup(&s);
    l.ensure_list(&fx.ctx(), "launch", "Launch", NOW).unwrap();
    let (sub, _, tok) = pending(&l, &fx, A);
    l.confirm(&fx.ctx(), &tok, Some("203.0.113.7"), NOW)
        .unwrap();
    pending(&l, &fx, B);
    let x = l
        .export(&fx.ctx(), &l.export_token(sub), None, NOW + 9)
        .unwrap();
    assert_eq!(x.email, A);
    assert_eq!(x.lists, vec![("news".to_string(), "confirmed".to_string())]);
    let acts: Vec<_> = x.consent.iter().map(|c| c.action.as_str()).collect();
    assert_eq!(acts, ["subscribe", "confirm", "export"]);
    assert!(
        !format!("{x:?}").contains(A),
        "Debug never prints the email"
    );
    assert!(x.to_json().contains(A) && !x.to_json().contains(B));
    let r = l.export(&fx.ctx(), &format!("{}.{}", sub + 1, "00"), None, NOW);
    assert!(matches!(r, Err(ListError::BadToken)));
}
