// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Brand-pack loader (step F1d of the shell split): one `brand.json` holds an
//! app's product name, window title and colours, bundle icons, about text and
//! NSIS art. Depends on serde + serde_json only: an app's build.rs includes this
//! file by `#[path]` (tauri never enters its build dependencies), checks the
//! pack against tauri.conf.json and emits [`BrandPack::rust_consts`].
//! Paths are relative to the directory holding brand.json, `/`-separated.

use std::path::Path;

use serde::Deserialize;

#[path = "brand_rules.rs"]
mod rules;
pub use rules::{check_tauri_conf, BrandError};
use rules::{hex_rgb, relative, relative_ok};

/// The schema version this loader reads.
pub const SCHEMA: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrandPack {
    pub schema: u32,
    /// Product name (tauri.conf.json `productName`, About/Hide/Quit menu text).
    pub product: String,
    /// The main window's title.
    pub title: String,
    pub colours: Colours,
    /// Bundle PNGs, in tauri.conf.json `bundle.icon` order.
    pub icons: Vec<String>,
    /// macOS icon set, listed after the PNGs.
    pub icns: Option<String>,
    /// Windows icon, listed last.
    pub ico: String,
    pub about: About,
    #[serde(default)]
    pub nsis: Nsis,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colours {
    /// `#rrggbb`: painted under the translucent body off Windows (WindowSpec::host_bg).
    pub host_bg: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct About {
    /// tauri.conf.json `bundle.shortDescription`.
    pub short_description: String,
    /// tauri.conf.json `bundle.category`.
    pub category: String,
}

/// tauri.conf.json `bundle.windows.nsis` art; None = Tauri's default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nsis {
    pub installer_icon: Option<String>,
    pub header_image: Option<String>,
    pub sidebar_image: Option<String>,
}

impl BrandPack {
    /// Parse and validate (no file checks).
    pub fn parse(json: &str) -> Result<Self, BrandError> {
        let pack: Self = serde_json::from_str(json).map_err(|e| BrandError::Json(e.to_string()))?;
        pack.validate()?;
        Ok(pack)
    }

    /// Parse `dir/brand.json` and check every file it names exists under `dir`.
    pub fn load(dir: &Path) -> Result<Self, BrandError> {
        let path = dir.join("brand.json");
        let json = std::fs::read_to_string(&path)
            .map_err(|e| BrandError::Json(format!("{}: {e}", path.display())))?;
        let pack = Self::parse(&json)?;
        for (field, rel) in pack.files() {
            let file = dir.join(rel);
            if !file.is_file() {
                return Err(BrandError::Missing(field, file));
            }
        }
        Ok(pack)
    }

    fn validate(&self) -> Result<(), BrandError> {
        if self.schema != SCHEMA {
            return Err(BrandError::Schema(self.schema));
        }
        let text = [("product", &self.product), ("title", &self.title)];
        let about = [
            ("about.short_description", &self.about.short_description),
            ("about.category", &self.about.category),
        ];
        if let Some((field, _)) = text.iter().chain(&about).find(|(_, v)| v.trim().is_empty()) {
            return Err(BrandError::Empty(field));
        }
        hex_rgb(&self.colours.host_bg)
            .ok_or_else(|| BrandError::Colour("colours.host_bg", self.colours.host_bg.clone()))?;
        if self.icons.is_empty() {
            return Err(BrandError::Empty("icons"));
        }
        match self.files().into_iter().find(|(_, p)| !relative_ok(p)) {
            Some((field, p)) => Err(BrandError::Path(field, p.to_owned())),
            None if !self.ico.ends_with(".ico") => Err(BrandError::Path("ico", self.ico.clone())),
            None => Ok(()),
        }
    }

    /// Every file the pack names, with its field.
    pub fn files(&self) -> Vec<(&'static str, &str)> {
        let mut out: Vec<_> = self.icons.iter().map(|p| ("icons", p.as_str())).collect();
        out.extend(self.icns.as_deref().map(|p| ("icns", p)));
        out.push(("ico", &self.ico));
        let n = &self.nsis;
        let art = [
            ("nsis.installer_icon", &n.installer_icon),
            ("nsis.header_image", &n.header_image),
            ("nsis.sidebar_image", &n.sidebar_image),
        ];
        out.extend(art.iter().filter_map(|(f, p)| p.as_deref().map(|p| (*f, p))));
        out
    }

    /// `colours.host_bg` as RGB (validated by [`BrandPack::parse`]).
    pub fn host_bg(&self) -> [u8; 3] {
        hex_rgb(&self.colours.host_bg).unwrap_or_default()
    }

    /// tauri.conf.json `bundle.icon`: PNGs, icns, ico, each relative to `conf_dir`.
    /// Both dirs absolute (e.g. from CARGO_MANIFEST_DIR).
    pub fn tauri_icons(&self, pack_dir: &Path, conf_dir: &Path) -> Vec<String> {
        let all = self
            .icons
            .iter()
            .map(String::as_str)
            .chain(self.icns.as_deref())
            .chain([self.ico.as_str()]);
        all.map(|p| relative(conf_dir, &pack_dir.join(p))).collect()
    }

    /// The Rust constants an app's build.rs writes to OUT_DIR for `include!`.
    pub fn rust_consts(&self) -> String {
        let [r, g, b] = self.host_bg();
        format!(
            "// Generated from brand.json by build.rs (meiux_shell::brand). Do not edit.\n\
             pub const PRODUCT: &str = {:?};\npub const TITLE: &str = {:?};\n\
             pub const HOST_BG: [u8; 3] = [{r:#04x}, {g:#04x}, {b:#04x}];\n",
            self.product, self.title
        )
    }
}

#[cfg(test)]
#[path = "brand_tests.rs"]
mod tests;
