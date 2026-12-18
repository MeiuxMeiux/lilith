//! W3-02b1: links are reserved by a redeem and spent only by a successful finish;
//! every new passkey records who established it.

use super::tests_rig::*;
use super::*;
use crate::webauthn::softkey::SoftKey;
use crate::webauthn::CHALLENGE_TTL_MS;

const ORIGIN: &str = "https://nocturne.test";

fn by_of(r: &Rig, device: Ulid) -> Option<String> {
    let all = r.d.list(&r.store, r.editor, r.editor).unwrap();
    all.into_iter()
        .find(|d| d.id == device)
        .unwrap()
        .established_by
}

#[test]
fn link_survives_a_failed_finish_and_works_once_after() {
    let r = rig();
    let p = r.passkey(r.editor, "a");
    assert_eq!(by_of(&r, p), None, "legacy rows stay NULL");
    let (_, s) = r.stepped(r.editor, p);
    let link = r.d.create_link(&r.store, &r.audit, &s, r.editor).unwrap();
    let (ch, ccr) = r.d.redeem_link(&r.store, &link.token).unwrap();
    let mut evil = SoftKey::new("phone", "https://nocturne.example");
    let bad =
        r.d.finish_link(&r.store, &r.audit, ch, &evil.register(&ccr), "Phone");
    assert!(matches!(bad, Err(Error::Passkey(_))), "{bad:?}");
    let (ch, ccr) = r.d.redeem_link(&r.store, &link.token).unwrap();
    let mut key = SoftKey::new("phone", ORIGIN);
    let dev =
        r.d.finish_link(&r.store, &r.audit, ch, &key.register(&ccr), "Phone")
            .unwrap();
    assert_eq!(
        by_of(&r, dev),
        Some(s.id.to_string()),
        "the minting session"
    );
    assert!(matches!(
        r.d.redeem_link(&r.store, &link.token),
        Err(Error::LinkUsed)
    ));
    let added = r
        .events()
        .iter()
        .filter(|e| matches!(e, Event::Added { .. }))
        .count();
    assert_eq!(added, 1, "only the successful finish is audited");
}

#[test]
fn double_redeem_loses_and_an_abandoned_reservation_lapses() {
    let r = rig();
    let p = r.passkey(r.editor, "a");
    let (_, s) = r.stepped(r.editor, p);
    let link = r.d.create_link(&r.store, &r.audit, &s, r.editor).unwrap();
    let (first, ccr) = r.d.redeem_link(&r.store, &link.token).unwrap();
    assert!(matches!(
        r.d.redeem_link(&r.store, &link.token),
        Err(Error::LinkBusy)
    ));
    r.clock.advance(CHALLENGE_TTL_MS - 1);
    assert!(matches!(
        r.d.redeem_link(&r.store, &link.token),
        Err(Error::LinkBusy)
    ));
    r.clock.advance(1);
    let (second, ccr2) = r.d.redeem_link(&r.store, &link.token).unwrap();
    let mut key = SoftKey::new("tablet", ORIGIN);
    let stale =
        r.d.finish_link(&r.store, &r.audit, first, &key.register(&ccr), "Tab");
    assert!(matches!(stale, Err(Error::NotYourCeremony)), "{stale:?}");
    r.d.finish_link(&r.store, &r.audit, second, &key.register(&ccr2), "Tab")
        .unwrap();
}

#[test]
fn a_reserved_link_past_expiry_still_finishes_but_never_redeems() {
    let r = rig();
    let p = r.passkey(r.editor, "a");
    let (_, s) = r.stepped(r.editor, p);
    let link = r.d.create_link(&r.store, &r.audit, &s, r.editor).unwrap();
    r.clock.advance(LINK_TTL_MS - 1);
    let (ch, ccr) = r.d.redeem_link(&r.store, &link.token).unwrap();
    r.clock.advance(2);
    let mut key = SoftKey::new("phone", ORIGIN);
    r.d.finish_link(&r.store, &r.audit, ch, &key.register(&ccr), "Phone")
        .unwrap();
    let late =
        r.d.create_link(&r.store, &r.audit, &r.stepped(r.editor, p).1, r.editor);
    let late = late.unwrap();
    r.clock.advance(LINK_TTL_MS);
    assert!(matches!(
        r.d.redeem_link(&r.store, &late.token),
        Err(Error::LinkExpired)
    ));
}

#[test]
fn same_device_add_records_the_adding_session() {
    let r = rig();
    let p = r.passkey(r.editor, "a");
    let (_, s) = r.stepped(r.editor, p);
    let (ch, ccr) = r.d.start_add(&r.store, &s).unwrap();
    let mut key = SoftKey::new("laptop", ORIGIN);
    let dev =
        r.d.finish_add(&r.store, &r.audit, &s, ch, &key.register(&ccr), "Laptop")
            .unwrap();
    assert_eq!(by_of(&r, dev), Some(s.id.to_string()));
}

#[test]
fn concurrent_redeems_reserve_once() {
    let r = rig();
    let p = r.passkey(r.editor, "a");
    let (_, s) = r.stepped(r.editor, p);
    let link = r.d.create_link(&r.store, &r.audit, &s, r.editor).unwrap();
    let wins = std::thread::scope(|t| {
        let go = || t.spawn(|| r.d.redeem_link(&r.store, &link.token).is_ok());
        let hs: Vec<_> = (0..8).map(|_| go()).collect();
        hs.into_iter()
            .map(|h| h.join().unwrap())
            .filter(|ok| *ok)
            .count()
    });
    assert_eq!(wins, 1, "exactly one redeem reserves the link");
}
