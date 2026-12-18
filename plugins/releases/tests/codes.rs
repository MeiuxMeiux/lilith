//! Beta codes: shown once, stored hashed, revoked never deleted; grants expire and die
//! with their code.

use crate::common;

use common::{shelf, store, walled};
use lilith_plugin_releases::codes::{digest, GRANT_MS};

#[test]
fn code_unlocks_once_minted_and_is_stored_hashed() {
    let st = store("codes-hash");
    let s = lilith_plugin_releases::Shelf::new(walled(&st), std::sync::Arc::new(|| 5));
    let code = s.mint_code("Nocturne tester").unwrap();
    assert_eq!(code.len(), 23, "{code}");
    let rows = st
        .read(|c| c.all::<(String, String)>("SELECT hash, label FROM releases_codes", ()))
        .unwrap();
    assert_eq!(rows, vec![(digest(&code), "Nocturne tester".to_string())]);
    assert!(!rows[0].0.contains(&code[..5]), "no plain code at rest");
    let lower = code.to_lowercase().replace('-', " ");
    assert!(
        s.unlock(&lower).unwrap().is_some(),
        "case and dashes ignored"
    );
    assert!(s.unlock("NOPE-NOPE").unwrap().is_none());
    assert!(s.unlock(&"A".repeat(65)).unwrap().is_none());
    assert!(s.mint_code("  ").is_err());
}

#[test]
fn grant_expires_and_dies_with_a_revoked_code() {
    let (s, clock) = shelf("codes-grant");
    let code = s.mint_code("tester").unwrap();
    let g = s.unlock(&code).unwrap().unwrap();
    assert!(s.grant_ok(&g).unwrap());
    let flip = if g.ends_with('0') { '1' } else { '0' };
    assert!(!s.grant_ok(&format!("{}{flip}", &g[..47])).unwrap());
    assert!(!s.grant_ok("../../etc").unwrap());
    clock.advance(GRANT_MS);
    assert!(!s.grant_ok(&g).unwrap(), "expired at the hour");
    let g2 = s.unlock(&code).unwrap().unwrap();
    let fp = s.codes().unwrap()[0].fingerprint.clone();
    assert_eq!(s.revoke_code(&fp).unwrap(), 1);
    assert!(!s.grant_ok(&g2).unwrap(), "revoked code kills live grants");
    assert!(s.unlock(&code).unwrap().is_none());
    let view = s.codes().unwrap();
    assert_eq!(
        (view.len(), view[0].revoked),
        (1, true),
        "revoke keeps the row"
    );
    assert!(s.revoke_code("zz").is_err());
}
