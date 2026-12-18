//! SVG -> PNG with resvg at one of the fixed [`Size`]s. Fonts: only the bytes passed to
//! [`Renderer::new`] (a pack's TTF/OTF files), no system scan; the first face's family is
//! the default. Image hrefs resolve to nothing and there is no resources dir, so a render
//! reads no file and makes no request. Input and output are size-capped.

use std::sync::Arc;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{fontdb, FontdbResolver, ImageHrefResolver, Options, Resolvers, Tree};

use crate::Size;

/// Largest filled template accepted, in bytes.
pub const MAX_SVG: usize = 512 * 1024;
/// Largest PNG returned, in bytes.
pub const MAX_PNG: usize = 8 * 1024 * 1024;

/// Why a render failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    TooLarge(&'static str),
    Svg(String),
    Png(String),
}

/// A renderer holding its font database (built once from the caller's bytes).
#[derive(Debug, Clone)]
pub struct Renderer {
    fonts: Arc<fontdb::Database>,
    family: String,
}

impl Renderer {
    /// A renderer over exactly these font files (unparseable bytes are skipped).
    pub fn new(fonts: &[Vec<u8>]) -> Self {
        let mut db = fontdb::Database::new();
        for f in fonts {
            db.load_font_data(f.clone());
        }
        let family = db
            .faces()
            .next()
            .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
            .unwrap_or_default();
        Self {
            fonts: Arc::new(db),
            family,
        }
    }

    /// Font faces loaded (zero = text renders as nothing, never a system fallback).
    pub fn faces(&self) -> usize {
        self.fonts.len()
    }

    /// The default family (the first face's), empty with no fonts.
    pub fn family(&self) -> &str {
        &self.family
    }

    /// Render `svg` scaled (aspect kept) into a `size` PNG. Same input, same bytes.
    pub fn png(&self, svg: &str, size: Size) -> Result<Vec<u8>, RenderError> {
        if svg.len() > MAX_SVG {
            return Err(RenderError::TooLarge("svg"));
        }
        let opt = Options {
            font_family: self.family.clone(),
            resources_dir: None,
            ..Options::default()
        };
        let db = self.fonts.clone();
        let font = FontdbResolver::new(move || db);
        let res = Resolvers {
            image_href: ImageHrefResolver {
                resolve_data: Box::new(|_, _, _, _| None),
                resolve_string: Box::new(|_, _, _| None),
            },
            font: &font,
        };
        let tree = Tree::from_str(svg, &opt, &res).map_err(|e| RenderError::Svg(e.to_string()))?;
        let (w, h) = size.px();
        let mut pix = Pixmap::new(w, h).ok_or_else(|| RenderError::Png("pixmap".into()))?;
        let t = tree.size();
        let k = (w as f32 / t.width()).min(h as f32 / t.height());
        resvg::render(&tree, Transform::from_scale(k, k), &mut pix.as_mut());
        let png = pix
            .encode_png()
            .map_err(|e| RenderError::Png(e.to_string()))?;
        if png.len() > MAX_PNG {
            return Err(RenderError::TooLarge("png"));
        }
        Ok(png)
    }
}
