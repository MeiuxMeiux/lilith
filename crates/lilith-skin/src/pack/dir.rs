//! A product's own skin packs (`<product>/site/skins/<id>/`), loaded once at boot. A bad pack
//! is skipped with its reason (the host logs it); it never fails boot or a request.
//! Product packs must also pass WCAG AA on every checker pair in both variants.
use crate::derive_color::{parse_hex, ratio};
use crate::season::skin_variants;
use crate::{FontCatalog, Pack, PAIRS};
use std::{fs, path::Path};

/// Packs read from one product dir at most; the rest are skipped.
pub const MAX_PACKS: usize = 16;
const AA: f64 = 4.5;

/// The packs that loaded (sorted by id) and why each other entry was skipped.
#[derive(Debug, Default)]
pub struct Product {
    pub packs: Vec<Pack>,
    pub skipped: Vec<Skipped>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub entry: String,
    pub reason: String,
}

/// The first checker pair under AA, as a reason; `None` when both variants pass.
pub fn aa_failure(css: &str) -> Option<String> {
    let (dark, light) = skin_variants(css);
    for (variant, t) in [("dark", &dark), ("light", &light)] {
        for (fg, bg) in PAIRS {
            let hex = |k: &str| t.get(k).and_then(|h| parse_hex(h));
            let r = match (hex(fg), hex(bg)) {
                (Some(f), Some(b)) => ratio(f, b),
                _ => 0.0,
            };
            if r < AA {
                return Some(format!(
                    "contrast {variant}: {fg} on {bg} = {r:.2} (< {AA})"
                ));
            }
        }
    }
    None
}

fn one(path: &Path, name: &str, fonts: &FontCatalog) -> Result<Pack, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_dir() {
        return Err("not a directory (symlinks refused)".into());
    }
    let pack = Pack::load(path, fonts).map_err(|e| e.to_string())?;
    if pack.manifest.id != name {
        return Err(format!(
            "id '{}' differs from its directory",
            pack.manifest.id
        ));
    }
    aa_failure(&pack.css).map_or(Ok(pack), Err)
}

/// Every pack directly under `dir`; a missing `dir` is an empty product.
pub fn load_product(dir: &Path, fonts: &FontCatalog) -> Product {
    let mut out = Product::default();
    let Ok(rd) = fs::read_dir(dir) else {
        return out;
    };
    let mut names: Vec<String> = rd
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.'))
        .collect();
    names.sort();
    for name in names {
        let skip = |reason: String| Skipped {
            entry: name.clone(),
            reason,
        };
        if out.packs.len() >= MAX_PACKS {
            out.skipped.push(skip(format!("over {MAX_PACKS} packs")));
            continue;
        }
        match one(&dir.join(&name), &name, fonts) {
            Ok(p) => out.packs.push(p),
            Err(reason) => out.skipped.push(skip(reason)),
        }
    }
    out
}
