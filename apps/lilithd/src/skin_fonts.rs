//! DS-42: product packs' shipped fonts. The `@font-face` rules are built once per pack (the
//! packs are fixed after boot) and ride the pack sheet; `/assets/skin/<id>/<file>` serves
//! only the files a pack's manifest lists, immutable (the sheet URL carries `?v=`). DD-42: a
//! pack's `[art]` images ride the same route, their `--li-art-*` vars the same sheet.
use std::collections::BTreeMap;
use std::sync::OnceLock;

use lilith_skin::render::{art_asset, art_vars, font_asset, font_faces};
use lilith_skin::Pack;
use sha2::{Digest, Sha256};

static FACES: OnceLock<BTreeMap<String, String>> = OnceLock::new();

fn ver(bytes: &[u8]) -> String {
    Sha256::digest(bytes)[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The installed product pack `id`, its sheet ending in the `@font-face` rules it ships.
pub fn with_faces(id: &str) -> Option<Pack> {
    let mut p = super::product::get(id)?; // Some = installed, so the memo sees every pack
    let faces = FACES.get_or_init(|| {
        let all = super::product::packs().iter();
        all.map(|p| {
            (
                p.manifest.id.clone(),
                font_faces(p, ver) + &art_vars(p, ver),
            )
        })
        .collect()
    });
    if let Some(f) = faces.get(id).filter(|f| !f.is_empty()) {
        p.css = format!("{}\n{f}", p.css);
    }
    Some(p)
}

/// The bytes and mime of `file` shipped by product pack `id` as a `[[font]]` or an `[art]`
/// slot (DD-42); unlisted or unknown = `None`.
pub fn file(id: &str, file: &str) -> Option<(Vec<u8>, &'static str)> {
    let p = super::product::packs()
        .iter()
        .find(|p| p.manifest.id == id)?;
    if let Some(b) = font_asset(p, file) {
        return Some((b.to_vec(), "font/woff2"));
    }
    art_asset(p, file).map(|(b, m)| (b.to_vec(), m))
}
