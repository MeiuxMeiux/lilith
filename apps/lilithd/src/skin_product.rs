//! DS-07: the product's own skin packs, `<product>/site/skins/<id>/` beside the data dir (the
//! same product root brand.toml uses). Read once at boot; a bad pack or an id that an embedded
//! pack already uses is skipped with a logged warning, never a failed boot or a 500.
//! A pack with a non-default layout carries the layout rules after its tokens.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use lilith_skin::{load_product, FontCatalog, Pack};

static PRODUCT: OnceLock<Vec<Pack>> = OnceLock::new();

/// `<product>/site/skins` for the data dir `data_root` (product = its parent).
pub fn dir(data_root: &Path) -> Option<PathBuf> {
    Some(data_root.parent()?.join("site").join("skins"))
}

/// Load the product packs once; later calls are no-ops. Returns the skipped (entry, reason).
pub fn install(data_root: &Path, fonts: &FontCatalog) -> Vec<(String, String)> {
    let mut skipped = Vec::new();
    PRODUCT.get_or_init(|| {
        let Some(d) = dir(data_root) else {
            return Vec::new();
        };
        let p = load_product(&d, fonts);
        skipped.extend(p.skipped.into_iter().map(|s| (s.entry, s.reason)));
        let mut packs = Vec::new();
        for mut pack in p.packs {
            let id = pack.manifest.id.clone();
            if super::PACKS.iter().any(|e| e.0 == id) {
                skipped.push((id, "id taken by an embedded pack".into()));
                continue;
            }
            let extra = pack.manifest.layout.css();
            if !extra.is_empty() {
                pack.css = format!("{}\n{extra}", pack.css);
            }
            packs.push(pack);
        }
        packs
    });
    for (entry, reason) in &skipped {
        tracing::warn!(entry, reason, "product skin pack skipped");
    }
    skipped
}

/// Every installed product pack (empty before [`install`]).
pub fn packs() -> &'static [Pack] {
    PRODUCT.get().map(Vec::as_slice).unwrap_or(&[])
}

/// Id of the first product pack marked `admin = true`: the admin page's default look.
pub fn admin() -> Option<&'static str> {
    packs()
        .iter()
        .find(|p| p.manifest.admin)
        .map(|p| p.manifest.id.as_str())
}

/// The installed product pack `id`.
pub fn get(id: &str) -> Option<Pack> {
    packs().iter().find(|p| p.manifest.id == id).cloned()
}
