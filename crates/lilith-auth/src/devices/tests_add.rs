//! Adding devices: step-up gate, single-use 10-minute links, ceremony binding.

use lilith_store::Ulid;

use super::tests_rig::*;
use super::*;

#[test]
fn add_needs_fresh_step_up() {
    let r = rig();
    let p = r.passkey(r.editor, "a");
    let s = r.plain(r.editor, p);
    assert!(matches!(r.d.start_add(&r.store, &s), Err(Error::StepUp)));
    assert!(matches!(
        r.d.create_link(&r.store, &r.audit, &s, r.editor),
        Err(Error::StepUp)
    ));
    let (_, s) = r.stepped(r.editor, p);
    r.d.start_add(&r.store, &s).unwrap();
}

#[test]
fn link_redeem_is_exclusive() {
    let r = rig();
    let p = r.passkey(r.editor, "a");
    let (_, s) = r.stepped(r.editor, p);
    let link = r.d.create_link(&r.store, &r.audit, &s, r.editor).unwrap();
    assert_eq!(link.expires_ms, T0 + 10 * MIN);
    assert!(!format!("{link:?}").contains(&link.token));
    let ev = Event::LinkCreated {
        actor: r.editor,
        user: r.editor,
        link: link.id,
        expires_ms: link.expires_ms,
    };
    assert_eq!(r.events(), vec![ev]);
    r.d.redeem_link(&r.store, &link.token).unwrap();
    assert!(matches!(
        r.d.redeem_link(&r.store, &link.token),
        Err(Error::LinkBusy)
    ));
    assert!(matches!(
        r.d.redeem_link(&r.store, &"0".repeat(64)),
        Err(Error::LinkUnknown)
    ));
}

#[test]
fn link_expires_after_ten_minutes() {
    let r = rig();
    let p = r.passkey(r.editor, "a");
    let (_, s) = r.stepped(r.editor, p);
    let early = r.d.create_link(&r.store, &r.audit, &s, r.editor).unwrap();
    let late = r.d.create_link(&r.store, &r.audit, &s, r.editor).unwrap();
    r.clock.advance(10 * MIN - 1);
    r.d.redeem_link(&r.store, &early.token).unwrap();
    r.clock.advance(1);
    for _ in 0..2 {
        assert!(matches!(
            r.d.redeem_link(&r.store, &late.token),
            Err(Error::LinkExpired)
        ));
    }
}

#[test]
fn links_for_others_follow_live_rbac() {
    let r = rig();
    let (e, a, o) = (
        r.passkey(r.editor, "e"),
        r.passkey(r.admin, "a"),
        r.passkey(r.owner, "o"),
    );
    let (_, ed) = r.stepped(r.editor, e);
    assert!(r.d.create_link(&r.store, &r.audit, &ed, r.admin).is_err());
    let (_, ad) = r.stepped(r.admin, a);
    r.d.create_link(&r.store, &r.audit, &ad, r.editor).unwrap();
    assert!(matches!(
        r.d.create_link(&r.store, &r.audit, &ad, r.owner),
        Err(Error::Forbidden(_))
    ));
    let (_, ow) = r.stepped(r.owner, o);
    r.d.create_link(&r.store, &r.audit, &ow, r.admin).unwrap();
}

#[test]
fn ceremonies_are_bound_to_their_user_and_path() {
    let r = rig();
    let (e, a) = (r.passkey(r.editor, "e"), r.passkey(r.admin, "a"));
    let (_, ed) = r.stepped(r.editor, e);
    let (_, ad) = r.stepped(r.admin, a);
    let (theirs, _) = r.d.start_add(&r.store, &ad).unwrap();
    let resp = serde_json::from_value(serde_json::json!({
        "id": "AA", "rawId": "AA", "type": "public-key",
        "response": { "attestationObject": "AA", "clientDataJSON": "AA" }
    }))
    .unwrap();
    let finish = |s: &Session, ch: Ulid| r.d.finish_add(&r.store, &r.audit, s, ch, &resp, "x");
    assert!(matches!(finish(&ed, theirs), Err(Error::NotYourCeremony)));
    let link = r.d.create_link(&r.store, &r.audit, &ed, r.editor).unwrap();
    let (via_link, _) = r.d.redeem_link(&r.store, &link.token).unwrap();
    assert!(matches!(finish(&ed, via_link), Err(Error::NotYourCeremony)));
    let fl = |ch: Ulid| r.d.finish_link(&r.store, &r.audit, ch, &resp, "x");
    assert!(matches!(fl(theirs), Err(Error::NotYourCeremony)));
    assert!(matches!(fl(via_link), Err(Error::Passkey(_))));
    assert_eq!(r.events().len(), 1, "only the link creation was audited");
}
