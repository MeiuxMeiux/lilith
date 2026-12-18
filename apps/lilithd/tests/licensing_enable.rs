#![cfg(feature = "licensing")]
//! W1-13b: enabling licensing makes the Ed25519 signing key through the sdk
//! `on_enable` hook (sealed in the vault, never absent); a re-enable keeps the same key.

use crate::rig;

use lilithd::wire::licensing::ensure_signer;
use rig::rig;

fn signers(r: &rig::Rig) -> Vec<(String, Vec<u8>)> {
    let q = "SELECT public_key, sealed FROM licensing_signers ORDER BY id";
    r.booted.state.store.read(|c| c.all(q, [])).unwrap()
}

#[test]
fn enable_makes_the_signing_key_once() {
    let r = rig();
    let p = &r.booted.state.plugins;
    assert!(!p.is_enabled("licensing").unwrap());
    p.enable("licensing").unwrap();
    let first = signers(&r);
    assert_eq!(first.len(), 1, "one key after enable");
    assert!(first[0].0.starts_with("ed25519:"), "{}", first[0].0);
    assert!(
        !first[0].1.is_empty(),
        "the private key is sealed, not absent"
    );
    p.disable("licensing").unwrap();
    p.enable("licensing").unwrap();
    assert_eq!(signers(&r), first, "re-enable keeps the key");
    assert_eq!(ensure_signer(&r.booted.wiring).unwrap(), first[0].0);
}
