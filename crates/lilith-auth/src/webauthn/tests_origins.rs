//! HEARTH-01: extra origins, each its own relying party; quick tunnels refused.

use super::softkey::SoftKey;
use super::tests_rig::{rig, ORIGIN};
use super::*;

const DOMAIN: &str = "https://nocturne.example";

#[test]
fn check_origin_keeps_domains_and_localhost_only() {
    let ok = |s: &str| check_origin(s).unwrap();
    assert_eq!(
        ok("https://Nocturne.Example/"),
        (DOMAIN.into(), "nocturne.example".into())
    );
    assert_eq!(ok("http://localhost:8787").1, "localhost");
    assert_eq!(
        ok("https://nocturne.example:8443").0,
        "https://nocturne.example:8443"
    );
    for bad in [
        "http://nocturne.example",
        "https://127.0.0.1",
        "https://[::1]",
        "https://nocturne",
        "https://nocturne.example/admin",
        "https://nocturne.example/?q=1",
        "https://a:b@nocturne.example",
        "ftp://nocturne.example",
        "nocturne.example",
    ] {
        assert!(matches!(check_origin(bad), Err(Error::BadOrigin)), "{bad}");
    }
}

#[test]
fn quick_tunnel_names_are_refused_as_an_rp_id() {
    let r = rig();
    for t in [
        "https://quiet-owl-1.trycloudflare.com",
        "https://trycloudflare.com",
    ] {
        let e = r.pk.add_origin(&r.store, t, "s1");
        assert!(matches!(e, Err(Error::EphemeralOrigin)), "{t}");
    }
    assert_eq!(r.pk.origins(&r.store).unwrap(), vec![ORIGIN.to_string()]);
}

#[test]
fn a_passkey_on_an_added_origin_signs_in_there_and_only_there() {
    let r = rig();
    // Unknown origin: the primary answers, and a foreign key fails closed.
    let mut stray = SoftKey::new("stray", DOMAIN);
    let pk = r.pk.at(&r.store, Some(DOMAIN)).unwrap();
    let (ch, ccr) = pk.start_registration(&r.store, r.owner).unwrap();
    assert_eq!(ccr.public_key.rp.id, "nocturne.test");
    assert!(pk
        .finish_registration(&r.store, ch, &stray.register(&ccr), "x")
        .is_err());

    assert_eq!(
        r.pk.add_origin(&r.store, "https://nocturne.example/", "s1")
            .unwrap(),
        DOMAIN
    );
    r.pk.add_origin(&r.store, DOMAIN, "s1").unwrap(); // idempotent
    assert_eq!(r.pk.add_origin(&r.store, ORIGIN, "s1").unwrap(), ORIGIN); // primary: no row
    assert_eq!(
        r.pk.origins(&r.store).unwrap(),
        vec![ORIGIN.to_string(), DOMAIN.into()]
    );

    let pk =
        r.pk.at(&r.store, Some("https://NOCTURNE.example/"))
            .unwrap();
    assert_eq!(pk.primary(), DOMAIN);
    let mut key = SoftKey::new("domain", DOMAIN);
    let (ch, ccr) = pk.start_registration(&r.store, r.owner).unwrap();
    assert_eq!(ccr.public_key.rp.id, "nocturne.example");
    let id = pk
        .finish_registration(&r.store, ch, &key.register(&ccr), "Domain")
        .unwrap();

    let (ch, rcr) = pk.start_sign_in(&r.store).unwrap();
    let got = pk.finish_sign_in(&r.store, ch, &key.sign(&rcr)).unwrap();
    assert_eq!((got.user, got.passkey), (r.owner, id));

    // The same key against the primary relying party is refused (rp id hash, origin).
    let (ch, rcr) = r.pk.start_sign_in(&r.store).unwrap();
    assert!(r.pk.finish_sign_in(&r.store, ch, &key.sign(&rcr)).is_err());
    assert_eq!(r.pk.at(&r.store, None).unwrap().primary(), ORIGIN);
}
