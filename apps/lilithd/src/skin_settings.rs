//! W3-07b skin settings: `skin.default` (a pack id or a DIY seed set), `skin.mode_default`
//! (dark|light|auto), `skin.user_choice` (on|off). Saved as revision rows under [`KEY`] in
//! the settings revisions table (`crate::settings::skin` owns the routes).

use lilith_store::{Conn, Result};
use serde::{Deserialize, Serialize};

use super::{Mode, DEFAULT_ID};
use std::sync::RwLock;

/// The product's `lilith.toml` skin, set at boot when it names a loaded pack (UI review #9).
static PRODUCT: RwLock<Option<String>> = RwLock::new(None);

/// Boot: the product skin becomes the default until the admin saves one; unknown = no-op.
pub fn set_product(id: &str) {
    if super::known(id) {
        *PRODUCT.write().unwrap_or_else(|e| e.into_inner()) = Some(id.to_string());
    }
}

/// The product skin if one was set at boot, else the embedded default.
pub fn product_default() -> String {
    let p = PRODUCT.read().unwrap_or_else(|e| e.into_inner()).clone();
    p.unwrap_or_else(|| DEFAULT_ID.into())
}

/// Revision key in `plugin_settings_revs` (a dot: never a plugin id).
pub const KEY: &str = "lilith.skin";

/// The admin default: an embedded pack, or a DIY seed set (2..=4 #rrggbb).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Base {
    Pack(String),
    Seeds(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OnOff {
    On,
    Off,
}

/// `skin.default`, `skin.mode_default`, `skin.user_choice`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkinSettings {
    pub default: Base,
    pub mode_default: Mode,
    pub user_choice: OnOff,
}

impl Default for SkinSettings {
    fn default() -> Self {
        Self {
            default: Base::Pack(product_default()),
            mode_default: Mode::Auto,
            user_choice: OnOff::On,
        }
    }
}

/// The live settings (newest revision), else the defaults; a bad row reads as defaults.
pub fn current(c: &Conn<'_>) -> Result<(SkinSettings, i64)> {
    let row: Option<(String, i64)> = c.opt(
        "SELECT json, rev FROM plugin_settings_revs WHERE plugin = ?1 ORDER BY rev DESC LIMIT 1",
        [KEY],
    )?;
    Ok(row
        .and_then(|(j, rev)| Some((serde_json::from_str(&j).ok()?, rev)))
        .unwrap_or_default())
}
