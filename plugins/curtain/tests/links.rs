//! Switch and preview links: owner changes are audited, tokens are hashed at rest,
//! links expire and revoke at once.

use crate::common;

use common::{rig, HOUR};
use lilith_plugin_curtain::links::digest;
use lilith_plugin_curtain::service::DEFAULT_TEASER;

#[test]
fn switch_defaults_off_and_every_change_is_audited() {
    let r = rig("curtain-switch");
    let s = r.svc.state().unwrap();
    assert!(!s.on);
    assert_eq!(s.teaser, DEFAULT_TEASER);
    assert!(r.svc.set("owner-nyx", true, Some("soon")).unwrap().on);
    assert_eq!(r.svc.state().unwrap().teaser, "soon");
    let off = r.svc.set("owner-nyx", false, None).unwrap();
    assert_eq!((off.on, off.teaser.as_str()), (false, "soon"));
    for bad in ["admin", "p", "../x", "Soon", ""] {
        assert!(r.svc.set("owner-nyx", true, Some(bad)).is_err(), "{bad}");
    }
    assert!(
        !r.svc.state().unwrap().on,
        "a refused change changes nothing"
    );
    assert_eq!(r.actions(), ["curtain.on", "curtain.off"]);
    assert!(r
        .events
        .lock()
        .unwrap()
        .iter()
        .all(|e| e.actor == "owner-nyx"));
}

#[test]
fn token_is_hashed_at_rest_and_never_audited() {
    let r = rig("curtain-hash");
    let (link, token) = r
        .svc
        .mint("owner-nyx", "Nocturne press", 24 * HOUR)
        .unwrap();
    assert_eq!(token.len(), 64);
    let rows: Vec<(String, String)> = r
        .store
        .read(|c| c.all("SELECT id, token_hash FROM curtain_links", []))
        .unwrap();
    assert_eq!(rows, vec![(link.id.clone(), digest(&token))]);
    let q = "SELECT count(*) FROM curtain_links
             WHERE ?1 IN (id, token_hash, label, created_by) OR instr(token_hash, ?1) > 0";
    let n: (i64,) = r.store.read(|c| c.one(q, [&token])).unwrap();
    assert_eq!(n.0, 0, "the raw token is nowhere at rest");
    let ev = r.events.lock().unwrap();
    assert_eq!(ev.len(), 1);
    assert!(!ev[0].data.contains(&token) && !ev[0].data.contains(&digest(&token)));
}

#[test]
fn enter_counts_uses_and_expiry_closes_the_door() {
    let r = rig("curtain-expire");
    let (_, token) = r.svc.mint("owner-nyx", "Nocturne crew", 2 * HOUR).unwrap();
    assert_eq!(r.svc.enter(&token), Some(2 * 3600));
    r.advance(HOUR);
    assert_eq!(r.svc.enter(&token), Some(3600));
    let l = &r.svc.links().unwrap()[0];
    assert_eq!((l.uses, l.last_used_at.is_some()), (2, true));
    r.advance(HOUR);
    assert_eq!(r.svc.valid(&token), None);
    assert_eq!(r.svc.enter(&token), None);
    assert_eq!(r.svc.valid(&"0".repeat(64)), None);
    assert_eq!(r.svc.valid("not-a-token"), None);
}

#[test]
fn revoke_works_at_once_and_ttl_is_clamped() {
    let r = rig("curtain-revoke");
    let (link, token) = r.svc.mint("owner-nyx", "x", 10 * 365 * 24 * HOUR).unwrap();
    assert_eq!(link.expires_at - link.created_at, 90 * 24 * HOUR);
    assert!(r.svc.valid(&token).is_some());
    assert!(r.svc.revoke("owner-nyx", &link.id).unwrap());
    assert_eq!(r.svc.valid(&token), None);
    assert!(
        !r.svc.revoke("owner-nyx", &link.id).unwrap(),
        "second revoke is a no-op"
    );
    assert!(!r.svc.revoke("owner-nyx", "nope").unwrap());
    assert!(
        r.svc.links().unwrap()[0].revoked_at.is_some(),
        "revoked rows stay"
    );
    assert_eq!(r.actions(), ["curtain.link.mint", "curtain.link.revoke"]);
    let (short, _) = r.svc.mint("owner-nyx", "y", 1).unwrap();
    assert_eq!(short.expires_at - short.created_at, HOUR);
}
