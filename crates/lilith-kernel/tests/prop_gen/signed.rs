//! Signed packs: a key per iteration, `pack.sig` over any file list (so a test can pair
//! edited files with the old signature), and a mirror of the kernel's pack digest.
use ed25519_dalek::{Signer, SigningKey};
use lilith_kernel::packs::sig_file;

use super::packs::{entries, valid, Files};
use super::zipw::{build, stored};
use super::Rng;

/// A signed pack (key from the iteration) as zip entries, plus its public key.
pub fn signed(r: &mut Rng) -> (Files, [u8; 32], SigningKey) {
    let key = SigningKey::from_bytes(&r.next().to_le_bytes().repeat(4).try_into().unwrap());
    (valid(r), key.verifying_key().to_bytes(), key)
}

pub fn with_sig(
    r: &mut Rng,
    files: &[(String, Vec<u8>)],
    sig_of: &[(String, Vec<u8>)],
    k: &SigningKey,
) -> Vec<u8> {
    let tmp_digest = digest(sig_of);
    let text = sig_file(
        &k.verifying_key().to_bytes(),
        &k.sign(&tmp_digest).to_bytes(),
    );
    let mut es = entries(r, files);
    es.insert(r.below(es.len() + 1), stored("pack.sig", text.as_bytes()));
    build(&es)
}

/// Mirror of the kernel's pack digest (name, NUL, length, sha256(bytes)), sorted by name.
fn digest(files: &[(String, Vec<u8>)]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut list: Vec<_> = files.iter().collect();
    list.sort_by(|a, b| a.0.cmp(&b.0));
    let mut h = Sha256::new();
    for (n, b) in list {
        h.update(n.as_bytes());
        h.update([0]);
        h.update((b.len() as u64).to_be_bytes());
        h.update(Sha256::digest(b));
    }
    h.finalize().into()
}
