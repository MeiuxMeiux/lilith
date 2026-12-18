//! Leads: sealed address, duplicates refused per funnel, masked lists, status moves.

use crate::common::{rig, CONSENT};
use lilith_plugin_funnels::{leads, Error, LeadStatus};

const EMAIL: &str = "Wren.Sample@nocturne.test";

#[test]
fn a_second_sign_up_with_the_same_address_is_a_duplicate() {
    let r = rig();
    let (f, _) = r.launch();
    r.book.add_lead(&f, None, EMAIL, CONSENT).unwrap();
    let again = r
        .book
        .add_lead(&f, None, "  wren.sample@NOCTURNE.test ", CONSENT);
    assert!(matches!(again, Err(Error::Duplicate)), "{again:?}");
    let other = r
        .book
        .create_funnel("nocturne-admin", "waitlist", "Waitlist")
        .unwrap();
    r.book.add_lead(&other, None, EMAIL, CONSENT).unwrap();
    assert_eq!(r.book.leads(&f).unwrap().len(), 1);
}

#[test]
fn the_address_is_sealed_at_rest_and_masked_in_lists() {
    let r = rig();
    let (f, _) = r.launch();
    let id = r.book.add_lead(&f, None, EMAIL, CONSENT).unwrap();
    let raw = r.raw();
    for needle in [&b"wren.sample"[..], b"Wren.Sample", b"sample@nocturne"] {
        assert!(
            !raw.windows(needle.len()).any(|w| w == needle),
            "plaintext at rest"
        );
    }
    let list = r.book.leads(&f).unwrap();
    assert_eq!(list[0].masked, "w***@nocturne.test");
    assert_eq!(
        r.book.consent(&id).unwrap(),
        (CONSENT.to_owned(), crate::common::NOON)
    );
    assert_eq!(list[0].status, LeadStatus::New);
    assert_eq!(r.book.reveal(&id).unwrap(), "wren.sample@nocturne.test");
}

#[test]
fn bad_addresses_and_empty_consent_are_refused() {
    let r = rig();
    let (f, _) = r.launch();
    for bad in [
        "",
        "no-at",
        "@nocturne.test",
        "a@b",
        "a b@nocturne.test",
        "a@b@c.test",
    ] {
        assert!(leads::normalise(bad).is_none(), "{bad}");
        assert!(r.book.add_lead(&f, None, bad, CONSENT).is_err(), "{bad}");
    }
    assert!(r.book.add_lead(&f, None, EMAIL, "  ").is_err());
}

#[test]
fn status_moves_are_audited() {
    let r = rig();
    let (f, s) = r.launch();
    let v = r.live(&s, "A", 1);
    let id = r.book.add_lead(&f, Some(&v), EMAIL, CONSENT).unwrap();
    r.book
        .set_status("nocturne-admin", &id, LeadStatus::Won)
        .unwrap();
    let l = &r.book.leads(&f).unwrap()[0];
    assert_eq!(
        (l.status, l.variant.as_deref()),
        (LeadStatus::Won, Some(v.as_str()))
    );
    assert!(r
        .audit
        .lock()
        .unwrap()
        .iter()
        .any(|a| a.contains("funnels.lead")));
    let gone = r
        .book
        .set_status("nocturne-admin", "nope", LeadStatus::Lost);
    assert!(matches!(gone, Err(Error::NotFound)));
}
