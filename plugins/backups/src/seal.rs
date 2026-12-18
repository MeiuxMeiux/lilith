//! Seal: zstd then age-encrypt to the owner's recipient; [`open`] reverses it given an
//! identity the caller holds (restore drills, tests). No key lives in this crate.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use crate::{Error, Result};

const ZSTD_LEVEL: i32 = 3;

/// Compress and encrypt the file at `plain` into an age ciphertext.
pub(crate) fn seal(plain: &Path, recipient: &crate::config::Recipient) -> Result<Vec<u8>> {
    let recipients = std::iter::once(recipient as &dyn age::Recipient);
    let encryptor =
        age::Encryptor::with_recipients(recipients).map_err(|e| Error::Encrypt(e.to_string()))?;
    let sealed = encryptor.wrap_output(Vec::new())?;
    let mut zstd = zstd::stream::Encoder::new(sealed, ZSTD_LEVEL)?;
    io::copy(&mut File::open(plain)?, &mut zstd)?;
    let mut sealed = zstd.finish()?;
    sealed.flush()?;
    Ok(sealed.finish()?)
}

/// Decrypt and decompress a sealed backup with `identity`; returns the database bytes.
pub fn open(ciphertext: &[u8], identity: &dyn age::Identity) -> Result<Vec<u8>> {
    let decryptor = age::Decryptor::new(ciphertext).map_err(|e| Error::Decrypt(e.to_string()))?;
    let reader = decryptor
        .decrypt(std::iter::once(identity))
        .map_err(|e| Error::Decrypt(e.to_string()))?;
    let mut out = Vec::new();
    zstd::stream::Decoder::new(reader)?.read_to_end(&mut out)?;
    Ok(out)
}
