//! Pack-shipped fonts (`[[font]]` in skin.toml): OFL woff2 files under `assets/`, capped
//! per pack. A family declared here may be used in `[fonts]` without being vendored.
use crate::{Manifest, SkinError};
use std::collections::BTreeMap;

/// Fonts one pack may ship.
pub const MAX_FONT_FILES: usize = 4;
/// Bytes of all shipped fonts in one pack.
pub const MAX_FONT_BYTES: usize = 512 * 1024;
/// The only licence accepted for a shipped font.
pub const LICENSE: &str = "OFL-1.1";
const MAX_FAMILY: usize = 64;

fn bad(msg: String) -> SkinError {
    SkinError::BadManifest(msg)
}

/// Every `[[font]]` names an OFL woff2 present in `assets` (magic `wOF2`), within the caps.
pub fn check(m: &Manifest, assets: &BTreeMap<String, Vec<u8>>) -> Result<(), SkinError> {
    if m.font_files.len() > MAX_FONT_FILES {
        return Err(bad(format!("more than {MAX_FONT_FILES} [[font]] files")));
    }
    let mut total = 0;
    for f in &m.font_files {
        let fam_ok = (1..=MAX_FAMILY).contains(&f.family.len())
            && f.family
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-');
        if !fam_ok {
            return Err(bad(format!(
                "font family '{}' must be [A-Za-z0-9 -]{{1,{MAX_FAMILY}}}",
                f.family
            )));
        }
        if f.license != LICENSE {
            return Err(bad(format!("font '{}': license must be {LICENSE}", f.file)));
        }
        let name = f
            .file
            .strip_prefix("assets/")
            .filter(|n| n.ends_with(".woff2") && super::safe_name(n))
            .ok_or_else(|| bad(format!("font '{}' must be assets/<name>.woff2", f.file)))?;
        let bytes = assets
            .get(name)
            .ok_or_else(|| bad(format!("font '{}' missing", f.file)))?;
        if !bytes.starts_with(b"wOF2") {
            return Err(bad(format!("font '{}' is not woff2", f.file)));
        }
        total += bytes.len();
        if total > MAX_FONT_BYTES {
            return Err(SkinError::TooLarge(format!(
                "fonts over {MAX_FONT_BYTES} bytes"
            )));
        }
    }
    Ok(())
}
