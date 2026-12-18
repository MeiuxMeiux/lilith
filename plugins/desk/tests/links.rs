//! W4-09 draft links: 32 random bytes (hex), stored hashed, rotate kills the old token,
//! revoke kills it, expiry on the manual clock. Rows stay.
mod common;

use common::*;
use lilith_plugin_desk::links::{hash, LINK_MS};
use lilith_plugin_desk::{Error, Kind};

#[test]
fn mint_open_rotate_revoke_expire() {
    let r = rig("links");
    let s = r.desk.pitch(WRITER, Kind::Feature, "Shared draft").unwrap();
    let m = r.desk.mint_link(ED, &s.id, None).unwrap();
    assert_eq!(m.token.len(), 64, "32 bytes hex");
    assert_eq!(m.link.expires_at, T0 + LINK_MS);
    let q = "SELECT token_hash FROM desk_links";
    let (stored,) = r.store.read(|c| c.one::<(String,)>(q, [])).unwrap();
    assert_eq!(stored, hash(&m.token));
    assert_ne!(stored, m.token, "never the token itself");
    assert_eq!(r.desk.open_link(&m.token).unwrap().id, s.id);

    let n = r.desk.rotate_link(ED, &m.link.id).unwrap();
    assert_ne!(n.token, m.token);
    assert_eq!(n.link.expires_at, m.link.expires_at, "same remaining life");
    assert!(
        matches!(r.desk.open_link(&m.token), Err(Error::DeadLink)),
        "old dies"
    );
    assert_eq!(r.desk.open_link(&n.token).unwrap().id, s.id);
    assert!(matches!(
        r.desk.rotate_link(ED, &m.link.id),
        Err(Error::DeadLink)
    ));

    r.desk.revoke_link(ED, &n.link.id).unwrap();
    assert!(matches!(r.desk.open_link(&n.token), Err(Error::DeadLink)));

    let short = r.desk.mint_link(ED, &s.id, Some(60_000)).unwrap();
    r.advance(59_999);
    assert!(r.desk.open_link(&short.token).is_ok());
    r.advance(1);
    assert!(
        matches!(r.desk.open_link(&short.token), Err(Error::DeadLink)),
        "expired"
    );
    assert_eq!(r.count("desk_links"), 3, "rows kept");
}

#[test]
fn link_rules() {
    let r = rig("links_rules");
    let s = r.desk.pitch(WRITER, Kind::News, "x").unwrap();
    assert!(matches!(
        r.desk.mint_link(WRITER, &s.id, None),
        Err(Error::Forbidden("desk.review"))
    ));
    assert!(matches!(
        r.desk.mint_link(ED, &s.id, Some(0)),
        Err(Error::Bad(_))
    ));
    assert!(matches!(
        r.desk.mint_link(ED, "nope", None),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(r.desk.open_link("short"), Err(Error::DeadLink)));
    assert!(matches!(
        r.desk.open_link(&"0".repeat(64)),
        Err(Error::DeadLink)
    ));
}
