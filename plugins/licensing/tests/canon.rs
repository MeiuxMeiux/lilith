//! Canonical bytes (golden), clock skew +-10 min, grace math at the boundary, and the
//! human key format. Signing keys here come from OS randomness, never a constant.

use ed25519_dalek::SigningKey;
use licensing::sign::{parse_public, public_text, sign, verify};
use licensing::{HumanKey, KeyError, Lease, LeaseError, Status, SKEW_SECS};

const ISSUED: i64 = 1_790_000_000;
const DAY: i64 = 86_400;

fn lease() -> Lease {
    Lease {
        device: "studio-mac \"2\"\n".into(),
        expires: ISSUED + 30 * DAY,
        grace_days: 7,
        issued: ISSUED,
        key_id: "0a1b2c3d4e5f6071".into(),
        plan: "studio".into(),
        product: "Nocturne".into(),
        seats: 3,
    }
}

#[test]
fn golden_canonical_bytes() {
    let want = concat!(
        r#"{"device":"studio-mac \"2\"\u000a","expires":1792592000,"grace_days":7,"#,
        r#""issued":1790000000,"key_id":"0a1b2c3d4e5f6071","plan":"studio","#,
        r#""product":"Nocturne","seats":3}"#
    );
    assert_eq!(lease().canonical(), want);
    assert_eq!(Lease::from_canonical(want).unwrap(), lease());
    // Same data, other spelling (spaces, key order) is not canonical.
    let loose = want.replace(",\"seats\"", ", \"seats\"");
    assert_eq!(Lease::from_canonical(&loose), Err(LeaseError::Malformed));
}

#[test]
fn clock_skew_ten_minutes_both_ways() {
    let l = lease();
    assert_eq!(l.status(ISSUED - SKEW_SECS), Ok(Status::Active));
    assert_eq!(l.status(ISSUED - SKEW_SECS - 1), Err(LeaseError::NotYet));
    assert_eq!(l.status(l.expires + SKEW_SECS), Ok(Status::Active));
    assert_eq!(l.status(l.expires + SKEW_SECS + 1), Ok(Status::Grace));
}

#[test]
fn grace_boundary() {
    let l = lease();
    let end = l.expires + 7 * DAY;
    assert_eq!(l.grace_end(), end);
    assert_eq!(l.status(end + SKEW_SECS), Ok(Status::Grace));
    assert_eq!(l.status(end + SKEW_SECS + 1), Err(LeaseError::Expired));
    let none = Lease {
        grace_days: 0,
        ..lease()
    };
    assert_eq!(
        none.status(none.expires + SKEW_SECS + 1),
        Err(LeaseError::Expired)
    );
}

#[test]
fn signed_text_verifies_through_the_skew() {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).unwrap();
    let sk = SigningKey::from_bytes(&b);
    let pk = parse_public(&public_text(&sk.verifying_key())).unwrap();
    let text = sign(&sk, &lease());
    assert!(verify(&pk, "Nocturne", &text, ISSUED - SKEW_SECS).is_ok());
    assert_eq!(
        verify(&pk, "Nocturne", &text, ISSUED - SKEW_SECS - 1),
        Err(LeaseError::NotYet)
    );
    assert!(parse_public("ed25519:zz").is_err() && parse_public("rsa:00").is_err());
}

#[test]
fn human_key_format() {
    let k = HumanKey::from_entropy(&[0u8; 15]);
    assert_eq!(k.display(), "00000-00000-00000-00000-00000");
    let k = HumanKey::from_entropy(&[0xff; 15]);
    let shown = k.display();
    assert_eq!(shown.len(), 29);
    assert!(shown.split('-').all(|g| g.len() == 5));
    // Case, hyphens, spaces and O/I/L folding are forgiven.
    let typed = shown.to_lowercase().replace('-', " ");
    assert_eq!(HumanKey::parse(&typed).unwrap(), k);
    let g = HumanKey::generate().unwrap();
    let folded = g.display().replace('0', "o").replace('1', "l");
    assert_eq!(HumanKey::parse(&folded).unwrap().key_id(), g.key_id());
    assert_eq!(HumanKey::parse("ABCDE"), Err(KeyError::Length));
    assert_eq!(HumanKey::parse(&format!("{shown}0")), Err(KeyError::Length));
    assert_eq!(
        HumanKey::parse("UUUUU-00000-00000-00000-00000"),
        Err(KeyError::Symbol)
    );
    // Any single substituted data symbol is caught by the check symbol.
    let s = g.display();
    for (i, c) in s.char_indices().filter(|(i, c)| *c != '-' && *i < 28) {
        let sub = if c == '7' { '8' } else { '7' };
        let bad = format!("{}{sub}{}", &s[..i], &s[i + 1..]);
        assert_eq!(HumanKey::parse(&bad), Err(KeyError::Check), "{i}");
    }
    assert!(!format!("{g:?}").contains(&s[..5]), "Debug is redacted");
}
