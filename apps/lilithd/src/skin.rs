//! Skins (W3-07b): the embedded data packs, the admin default (a pack or a DIY seed set run
//! through `lilith_skin::derive`), the mode default, and the per-visitor override. One place
//! decides the default, so the public site and the mail templates wear the same pack.
//! Vesper is the default. Fonts come from the kit's vendored catalog only.
//!
//! - [`css`]: one stylesheet per skin (dark, light, and `auto` via prefers-color-scheme).
//! - [`choice`]: the visitor's override, a revision table plus the `li_skin` cookie.
//! - [`stamp`]: the resolved skin + mode, stamped on `<html>` by the server (no flash).

#[path = "skin_choice.rs"]
pub mod choice;
#[path = "skin_css.rs"]
pub mod css;
#[path = "skin_fonts.rs"]
pub mod fonts;
#[path = "skin_product.rs"]
pub mod product;
#[path = "skin_route.rs"]
pub mod route;
#[path = "skin_settings.rs"]
pub mod settings;
#[path = "skin_stamp.rs"]
pub mod stamp;
#[path = "skin_votes.rs"]
pub mod votes; // DS-24 flavor feedback
#[path = "skin_votes_route.rs"]
pub mod votes_route;

use lilith_skin::{FontCatalog, Pack, SkinError};

pub use choice::migration;

/// Every skin migration: the visitor choice, then the flavor feedback (DS-24).
pub fn migrations() -> Result<Vec<lilith_store::migrate::Migration>, lilith_store::migrate::Error> {
    Ok(vec![choice::migration()?, votes::migration()?])
}

/// Id of the embedded default skin.
pub const DEFAULT_ID: &str = "vesper";
/// Skin id stamped when the admin default is a DIY seed set.
pub const DIY_ID: &str = "diy";

macro_rules! packs {
    ($($id:literal),*) => {
        /// Every embedded data pack as (id, skin.toml, tokens.css), default first.
        const PACKS: &[(&str, &[u8], &[u8])] = &[$((
            $id,
            include_bytes!(concat!("../../../skins/", $id, "/skin.toml")),
            include_bytes!(concat!("../../../skins/", $id, "/tokens.css")),
        )),*];
    };
}
packs!(
    "vesper",
    "nocturne",
    "high-contrast",
    "ivory-serif",
    "obsidian-gold",
    "paper",
    "velvet"
);

/// The vendored font catalog (ui/kit/fonts/fonts.toml).
pub fn fonts() -> Result<FontCatalog, String> {
    FontCatalog::from_toml(include_str!("../../../ui/kit/fonts/fonts.toml")).map_err(e)
}

/// Boot: the vendored fonts, with the product packs beside `data_root` installed once (DS-07);
/// the product's `skin` is the default look until the admin saves one.
pub fn boot(data_root: &std::path::Path, skin: &str) -> Result<FontCatalog, String> {
    let f = fonts()?;
    product::install(data_root, &f);
    settings::set_product(skin);
    Ok(f)
}

/// The product `page.html` in pack `id`'s layout (the default layout when `id` is unknown).
pub fn page(id: &str, fonts: &FontCatalog) -> String {
    let layout = by_id(id, fonts).map(|p| p.manifest.layout);
    layout.unwrap_or_default().page_template()
}

/// The default skin pack, checked against `fonts`.
pub fn pack(fonts: &FontCatalog) -> Result<Pack, String> {
    by_id(DEFAULT_ID, fonts)
}

/// The embedded pack `id` (checked against `fonts`), else the installed product pack.
pub fn by_id(id: &str, fonts: &FontCatalog) -> Result<Pack, String> {
    let Some((_, toml, tokens)) = PACKS.iter().find(|p| p.0 == id) else {
        return fonts::with_faces(id).ok_or_else(|| format!("no skin pack '{id}'"));
    };
    let files = vec![
        ("skin.toml".to_string(), toml.to_vec()),
        ("tokens.css".to_string(), tokens.to_vec()),
    ];
    Pack::from_files(files, fonts).map_err(e)
}

/// Ids of every embedded pack (default first), then the product packs.
pub fn ids() -> impl Iterator<Item = &'static str> {
    let product = product::packs().iter().map(|p| p.manifest.id.as_str());
    PACKS.iter().map(|p| p.0).chain(product)
}

/// True when `id` names an embedded pack.
pub fn known(id: &str) -> bool {
    ids().any(|p| p == id)
}

/// Every pack that loads, as (id, display name).
pub fn names() -> Vec<(String, String)> {
    let Ok(f) = fonts() else { return Vec::new() };
    ids()
        .filter_map(|id| by_id(id, &f).ok())
        .map(|p| (p.manifest.id, p.manifest.name))
        .collect()
}

/// Display mode: a fixed variant, or `auto` (the browser's prefers-color-scheme).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Dark,
    Light,
    Auto,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Dark => "dark",
            Mode::Light => "light",
            Mode::Auto => "auto",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "dark" => Some(Mode::Dark),
            "light" => Some(Mode::Light),
            "auto" => Some(Mode::Auto),
            _ => None,
        }
    }
}

fn e(err: SkinError) -> String {
    err.to_string()
}
