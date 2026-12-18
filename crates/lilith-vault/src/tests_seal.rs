//! Per-plugin sealing (M8-04b) on temp-dir vaults; keys are runtime-only.

use crate::tests::Fx;
use crate::VaultError;

const ADDR: &[u8] = b"reader@nocturne.example";

#[test]
fn roundtrip_and_fresh_nonce() {
    let fx = Fx::new();
    let v = fx.vault();
    let a = v.seal_for("mail", "subscribers", ADDR).unwrap();
    let b = v.seal_for("mail", "subscribers", ADDR).unwrap();
    assert_ne!(a, b, "fresh nonce per seal");
    assert!(!a.windows(ADDR.len()).any(|w| w == ADDR));
    assert_eq!(
        v.open_for("mail", "subscribers", &a).unwrap().as_slice(),
        ADDR
    );
}

#[test]
fn other_plugin_or_purpose_cannot_open() {
    let fx = Fx::new();
    let v = fx.vault();
    let blob = v.seal_for("mail", "subscribers", ADDR).unwrap();
    for (p, u) in [
        ("roadmap", "subscribers"),
        ("mail", "outbox"),
        ("mai", "lsubscribers"),
    ] {
        assert!(
            matches!(v.open_for(p, u, &blob), Err(VaultError::Tampered)),
            "{p}/{u}"
        );
    }
    let mut bad = blob.clone();
    *bad.last_mut().unwrap() ^= 1;
    assert!(matches!(
        v.open_for("mail", "subscribers", &bad),
        Err(VaultError::Tampered)
    ));
    assert!(matches!(
        v.open_for("mail", "subscribers", b"x"),
        Err(VaultError::Tampered)
    ));
}

#[test]
fn rotation_keeps_old_blobs_and_mac_stable() {
    let fx = Fx::new();
    let v = fx.vault();
    let old = v.seal_for("mail", "subscribers", ADDR).unwrap();
    let mac = v.mac_for("mail", "subscribers", "lookup", ADDR).unwrap();
    v.rotate().unwrap();
    let new = v.seal_for("mail", "subscribers", ADDR).unwrap();
    assert_eq!(
        new[1..5],
        2u32.to_be_bytes(),
        "blob carries its key version"
    );
    assert_eq!(
        v.open_for("mail", "subscribers", &old).unwrap().as_slice(),
        ADDR
    );
    assert_eq!(
        v.open_for("mail", "subscribers", &new).unwrap().as_slice(),
        ADDR
    );
    drop(v);
    let again = fx.vault();
    assert_eq!(
        again
            .mac_for("mail", "subscribers", "lookup", ADDR)
            .unwrap(),
        mac
    );
}

#[test]
fn mac_separates_plugin_purpose_and_domain() {
    let fx = Fx::new();
    let v = fx.vault();
    let m = |p, u, d| v.mac_for(p, u, d, ADDR).unwrap();
    let base = m("mail", "subscribers", "lookup");
    assert_ne!(base, m("roadmap", "subscribers", "lookup"));
    assert_ne!(base, m("mail", "outbox", "lookup"));
    assert_ne!(base, m("mail", "subscribers", "token"));
    // A different vault (fresh master) gives a different MAC for the same inputs.
    let other = Fx::new().vault();
    assert_ne!(
        base,
        other
            .mac_for("mail", "subscribers", "lookup", ADDR)
            .unwrap()
    );
}

#[test]
fn bad_ids_and_oversize_are_invalid_without_echo() {
    let fx = Fx::new();
    let v = fx.vault();
    for (p, u) in [("", "x"), ("Mail", "x"), ("mail", "a/b"), ("mail", "")] {
        assert!(matches!(
            v.seal_for(p, u, ADDR),
            Err(VaultError::Invalid(_))
        ));
    }
    let big = vec![0u8; crate::MAX_SEALED + 1];
    assert!(matches!(
        v.seal_for("mail", "x", &big),
        Err(VaultError::Invalid(_))
    ));
    let e = v.open_for("roadmap", "x", &v.seal_for("mail", "x", ADDR).unwrap());
    assert!(!format!("{e:?}").contains("nocturne"));
}
