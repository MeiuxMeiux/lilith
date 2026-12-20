// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! brand.rs rules: the refusal type, `#rrggbb`, what a pack may name, and bundle
//! paths relative to tauri.conf.json.

use std::path::{Component, Path, PathBuf};

use super::SCHEMA;

/// Why a brand pack was refused; the message names the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrandError {
    Json(String),
    Schema(u32),
    Empty(&'static str),
    Colour(&'static str, String),
    Path(&'static str, String),
    Missing(&'static str, PathBuf),
}

impl std::fmt::Display for BrandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(e) => write!(f, "brand.json: {e}"),
            Self::Schema(v) => write!(f, "brand.json: schema {v} is not {SCHEMA}"),
            Self::Empty(field) => write!(f, "brand.json: `{field}` is empty"),
            Self::Colour(field, v) => write!(f, "brand.json: `{field}` = {v:?} is not #rrggbb"),
            Self::Path(field, v) => {
                write!(f, "brand.json: `{field}` = {v:?} is not a relative /-separated path")
            }
            Self::Missing(field, p) => {
                write!(f, "brand.json: `{field}` file {} does not exist", p.display())
            }
        }
    }
}

impl std::error::Error for BrandError {}

pub fn hex_rgb(s: &str) -> Option<[u8; 3]> {
    let hex =
        s.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

pub fn relative_ok(p: &str) -> bool {
    !p.is_empty() && !p.contains('\\') && !p.contains(':') && !p.starts_with('/')
}

/// Lexically normalized: `.` dropped, `a/..` folded.
fn normalize(p: &Path) -> Vec<Component<'_>> {
    let mut out: Vec<Component> = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.last(), Some(Component::Normal(_))) => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// `to` relative to directory `from`, `/`-separated.
pub fn relative(from: &Path, to: &Path) -> String {
    let (from, to) = (normalize(from), normalize(to));
    let same = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let up = std::iter::repeat_n("..".to_owned(), from.len() - same);
    let down = to[same..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned());
    up.chain(down).collect::<Vec<_>>().join("/")
}

/// tauri.conf.json (`conf`, in `conf_dir`) names exactly what the pack does: product,
/// bundle icons, short description, category and NSIS art. Err lists each drift.
pub fn check_tauri_conf(
    pack: &super::BrandPack,
    conf: &serde_json::Value,
    pack_dir: &Path,
    conf_dir: &Path,
) -> Result<(), String> {
    let text = |v: &serde_json::Value| v.as_str().map(str::to_owned);
    let rel = |p: &Option<String>| p.as_deref().map(|p| relative(conf_dir, &pack_dir.join(p)));
    let (bundle, nsis) = (&conf["bundle"], &conf["bundle"]["windows"]["nsis"]);
    let icons: Option<Vec<String>> =
        bundle["icon"].as_array().map(|a| a.iter().filter_map(text).collect());
    let n = &pack.nsis;
    let pairs = [
        ("productName", text(&conf["productName"]), Some(pack.product.clone())),
        (
            "bundle.shortDescription",
            text(&bundle["shortDescription"]),
            Some(pack.about.short_description.clone()),
        ),
        ("bundle.category", text(&bundle["category"]), Some(pack.about.category.clone())),
        (
            "bundle.icon",
            icons.map(|i| i.join(", ")),
            Some(pack.tauri_icons(pack_dir, conf_dir).join(", ")),
        ),
        ("nsis.installerIcon", text(&nsis["installerIcon"]), rel(&n.installer_icon)),
        ("nsis.headerImage", text(&nsis["headerImage"]), rel(&n.header_image)),
        ("nsis.sidebarImage", text(&nsis["sidebarImage"]), rel(&n.sidebar_image)),
    ];
    let drift: Vec<String> = pairs
        .iter()
        .filter(|(_, conf, pack)| conf != pack)
        .map(|(key, conf, pack)| {
            format!("tauri.conf.json `{key}` = {conf:?}, brand.json says {pack:?}")
        })
        .collect();
    if drift.is_empty() {
        Ok(())
    } else {
        Err(drift.join("\n"))
    }
}
