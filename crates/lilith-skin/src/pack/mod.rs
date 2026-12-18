//! A skin pack read fully into memory: nothing else touches the filesystem afterwards.
use crate::{manifest::Manifest, tokens, FontCatalog, SkinError};
use std::{collections::BTreeMap, fs, path::Path};

pub mod artfile;
mod dir;
mod fontfile;
pub mod motion;
pub use dir::{aa_failure, load_product, Product, Skipped, MAX_PACKS};
pub use fontfile::{LICENSE, MAX_FONT_BYTES, MAX_FONT_FILES};

pub const MAX_FILE: u64 = 256 * 1024;
pub const MAX_TOTAL: u64 = 4 * 1024 * 1024;
const MAX_FILES: usize = 256;
const MAX_DEPTH: usize = 6;

#[derive(Debug, Clone)]
pub struct Pack {
    pub manifest: Manifest,
    pub tokens: BTreeMap<String, String>,
    pub css: String,
    pub templates: BTreeMap<String, String>,
    pub assets: BTreeMap<String, Vec<u8>>,
    /// `[motion_preset]` from skin.toml (neutral when absent).
    pub motion: motion::Preset,
}

/// Template names are pack-relative, `/`-separated, never absolute or climbing.
pub fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && name
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

fn io(e: std::io::Error) -> SkinError {
    SkinError::Io(e.to_string())
}

/// Walk `dir`, rejecting symlinks and oversize files; yields (relative name, bytes).
fn walk(
    root: &Path,
    dir: &Path,
    depth: usize,
    total: &mut u64,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), SkinError> {
    if depth > MAX_DEPTH {
        return Err(SkinError::TooLarge("directory nesting".into()));
    }
    for e in fs::read_dir(dir).map_err(io)? {
        let e = e.map_err(io)?;
        let path = e.path();
        let rel = path
            .strip_prefix(root)
            .map_err(|_| SkinError::UnsafePath(path.display().to_string()))?;
        let rel = rel
            .to_str()
            .ok_or_else(|| SkinError::UnsafePath("non-utf8 name".into()))?
            .to_string();
        let meta = fs::symlink_metadata(&path).map_err(io)?;
        if meta.file_type().is_symlink() {
            return Err(SkinError::Symlink(rel));
        }
        if meta.is_dir() {
            walk(root, &path, depth + 1, total, out)?;
        } else if meta.is_file() {
            *total += meta.len();
            if meta.len() > MAX_FILE || *total > MAX_TOTAL || out.len() >= MAX_FILES {
                return Err(SkinError::TooLarge(rel));
            }
            out.push((rel, fs::read(&path).map_err(io)?));
        } else {
            return Err(SkinError::UnsafePath(rel));
        }
    }
    Ok(())
}

impl Pack {
    pub fn load(dir: &Path, fonts: &FontCatalog) -> Result<Self, SkinError> {
        let mut files = Vec::new();
        walk(dir, dir, 0, &mut 0, &mut files)?;
        Self::from_files(files, fonts)
    }

    /// A pack from `(relative name, bytes)` pairs, e.g. a skin embedded in a binary.
    /// Same name, layout and size rules as [`Pack::load`].
    pub fn from_files(
        files: Vec<(String, Vec<u8>)>,
        fonts: &FontCatalog,
    ) -> Result<Self, SkinError> {
        let total: u64 = files.iter().map(|f| f.1.len() as u64).sum();
        if total > MAX_TOTAL || files.iter().any(|f| f.1.len() as u64 > MAX_FILE) {
            return Err(SkinError::TooLarge("pack".into()));
        }
        let (mut manifest, mut css, mut preset) = (None, None, motion::Preset::default());
        let (mut templates, mut assets) = (BTreeMap::new(), BTreeMap::new());
        for (name, bytes) in files {
            if !safe_name(&name) {
                return Err(SkinError::UnsafePath(name));
            }
            let text = |b: Vec<u8>| {
                String::from_utf8(b)
                    .map_err(|_| SkinError::UnsafePath(format!("{name}: not utf-8")))
            };
            if name == "skin.toml" {
                let (rest, p) = motion::split(&text(bytes)?)?;
                (manifest, preset) = (Some(Manifest::parse(&rest, fonts)?), p);
            } else if name == "tokens.css" {
                css = Some(text(bytes)?);
            } else if let Some(t) = name.strip_prefix("templates/") {
                templates.insert(t.to_string(), text(bytes)?);
            } else if let Some(a) = name.strip_prefix("assets/") {
                assets.insert(a.to_string(), bytes);
            } else {
                return Err(SkinError::UnsafePath(format!("{name}: unexpected file")));
            }
        }
        let manifest =
            manifest.ok_or_else(|| SkinError::BadManifest("skin.toml missing".into()))?;
        let css = css.ok_or_else(|| SkinError::MissingToken("tokens.css".into()))?;
        let tokens = tokens::parse(&css)?;
        fontfile::check(&manifest, &assets)?;
        artfile::check(&manifest, &assets)?;
        Ok(Self {
            manifest,
            tokens,
            css,
            templates,
            assets,
            motion: preset,
        })
    }
}
