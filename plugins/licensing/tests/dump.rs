//! A dump of the plugin tables holds no private key bytes in clear: scan the database
//! file (and its WAL) for the raw 32-byte signing key, its hex, and the human keys.

use crate::common;

use common::{Fx, NOW, PRODUCT, YEAR};
use licensing::{issue_key, lease_for, signer, Terms};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn db_bytes(fx: &Fx) -> Vec<u8> {
    let mut all = Vec::new();
    for name in ["app.sqlite", "app.sqlite-wal"] {
        if let Ok(b) = std::fs::read(fx.dir.path().join(name)) {
            all.extend(b);
        }
    }
    all
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn db_file_holds_no_private_key_in_clear() {
    let fx = Fx::new();
    let ctx = fx.ctx();
    let public = signer::ensure(&ctx, NOW).unwrap();
    let k = issue_key(&ctx, (PRODUCT, "studio"), 1, NOW + YEAR, NOW).unwrap();
    lease_for(&ctx, &k.key.display(), "device-a", Terms::default(), NOW).unwrap();
    // The test opens the sealed blob itself to learn what to search for.
    let q = "SELECT sealed FROM licensing_signers";
    let sealed: Vec<(Vec<u8>,)> = fx.store.read(|c| c.all(q, [])).unwrap();
    let secret = ctx
        .seal(signer::PURPOSE)
        .unwrap()
        .open(&sealed[0].0)
        .unwrap();
    assert_eq!(secret.len(), 32);
    let raw = db_bytes(&fx);
    assert!(raw.len() > 4096, "scanned a real file");
    assert!(
        contains(&raw, public.as_bytes()),
        "public key is stored as text"
    );
    assert!(!contains(&raw, &secret), "raw signing key in the db file");
    assert!(
        !contains(&raw, hex(&secret).as_bytes()),
        "hex signing key in the db file"
    );
    let human = k.key.display().replace('-', "");
    assert!(
        !contains(&raw, human.as_bytes()),
        "human key stored in clear"
    );
    assert!(!contains(&raw, k.key.display().as_bytes()));
}
