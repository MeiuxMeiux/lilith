//! SVG -> PNG with resvg. Fonts come only from the vendored OFL files below (no
//! system font scan); image hrefs resolve to nothing (no file or network reads).

use std::sync::Arc;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{fontdb, FontdbResolver, ImageHrefResolver, Options, Resolvers, Tree};

use crate::card::{H, W};

/// Atkinson Hyperlegible 400/700 (OFL-1.1, `fonts/`), TTF from the ui/kit woff2 set.
const FONTS: [&[u8]; 2] = [
    include_bytes!("../fonts/atkinson-hyperlegible-400.ttf"),
    include_bytes!("../fonts/atkinson-hyperlegible-700.ttf"),
];

/// Why a render failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    Svg(String),
    Png(String),
}

/// A renderer holding the font database (built once).
#[derive(Debug, Clone)]
pub struct Renderer {
    fonts: Arc<fontdb::Database>,
}

impl Default for Renderer {
    fn default() -> Self {
        let mut db = fontdb::Database::new();
        for f in FONTS {
            db.load_font_data(f.to_vec());
        }
        Self {
            fonts: Arc::new(db),
        }
    }
}

impl Renderer {
    /// How many font faces are loaded (both vendored weights).
    pub fn faces(&self) -> usize {
        self.fonts.len()
    }

    /// Render a `W`x`H` SVG to PNG bytes. Same SVG, same bytes.
    pub fn png(&self, svg: &str) -> Result<Vec<u8>, RenderError> {
        let opt = Options {
            font_family: "Atkinson Hyperlegible".into(),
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
        let mut pix = Pixmap::new(W, H).ok_or_else(|| RenderError::Png("pixmap".into()))?;
        resvg::render(&tree, Transform::default(), &mut pix.as_mut());
        pix.encode_png()
            .map_err(|e| RenderError::Png(e.to_string()))
    }
}
