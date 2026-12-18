//! Pack-shipped admin art (`[art]` in skin.toml, DD-42): each slot names an image under
//! `assets/` whose bytes match its extension (png, jpg, webp), within the per-file cap.
use crate::{Manifest, SkinError};
use std::collections::BTreeMap;

/// The served name and mime of an `[art]` file (`assets/<name>.<ext>`), else `None`.
pub fn served(file: &str) -> Option<(&str, &'static str)> {
    let name = file
        .strip_prefix("assets/")
        .filter(|n| super::safe_name(n))?;
    let mime = match name.rsplit_once('.')?.1 {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => return None,
    };
    Some((name, mime))
}

/// True when `bytes` start with the magic of `mime`.
pub fn magic_ok(mime: &str, bytes: &[u8]) -> bool {
    match mime {
        "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "image/webp" => bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        _ => false,
    }
}

/// Every `[art]` slot names a present image of its declared type.
pub fn check(m: &Manifest, assets: &BTreeMap<String, Vec<u8>>) -> Result<(), SkinError> {
    let Some(art) = &m.art else {
        return Ok(());
    };
    for (slot, file) in art.slots() {
        let bad = |why: &str| SkinError::BadManifest(format!("art.{slot} '{file}' {why}"));
        let (name, mime) = served(file).ok_or_else(|| bad("must be assets/<name>.png|jpg|webp"))?;
        let bytes = assets.get(name).ok_or_else(|| bad("missing"))?;
        if !magic_ok(mime, bytes) {
            return Err(bad("does not match its extension"));
        }
    }
    Ok(())
}
