//! OG image from a title and the skin: a mesh background derived from the palette, with
//! the site name, an accent bar and the title (escaped, wrapped to three lines) drawn
//! on top. Text goes through lilith-echo's renderer (vendored OFL fonts, no system font
//! scan, no image hrefs), on a transparent layer composited here.

use image::{imageops, DynamicImage};
use lilith_echo::card::{esc, wrap, H, W};
use lilith_echo::render::Renderer;

use super::background::{render, Background};
use super::palette::{hex, Palette};
use super::{finish, LocalError, Result};

/// The transparent text layer as SVG (no background rect).
pub fn text_svg(title: &str, site: &str, p: &Palette) -> String {
    let mut lines = String::new();
    for (i, line) in wrap(title, 26, 3).iter().enumerate() {
        let y = 260 + i * 84;
        lines.push_str(&format!("<tspan x=\"96\" y=\"{y}\">{}</tspan>", esc(line)));
    }
    let site = wrap(site, 40, 1).concat();
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{W}\" height=\"{H}\" viewBox=\"0 0 {W} {H}\">\
         <rect x=\"0\" y=\"0\" width=\"24\" height=\"{H}\" fill=\"{ac}\"/>\
         <text font-family=\"Atkinson Hyperlegible\" font-weight=\"700\" font-size=\"40\" \
         fill=\"{ac}\" x=\"96\" y=\"130\">{site}</text>\
         <text font-family=\"Atkinson Hyperlegible\" font-weight=\"700\" font-size=\"72\" \
         fill=\"{fg}\">{lines}</text></svg>",
        ac = hex(p.accent),
        fg = hex(p.text),
        site = esc(&site),
    )
}

/// Compose the OG image (1200x630) for `title` on `site` in `palette`.
pub fn og_image(
    renderer: &Renderer,
    title: &str,
    site: &str,
    palette: &Palette,
) -> Result<Vec<u8>> {
    let mut base = render(Background::Mesh, W, H, palette)?.to_rgba8();
    let png = renderer
        .png(&text_svg(title, site, palette))
        .map_err(|e| LocalError::Render(format!("{e:?}")))?;
    let layer = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
        .map_err(|e| LocalError::Render(e.to_string()))?;
    imageops::overlay(&mut base, &layer.to_rgba8(), 0, 0);
    finish(&DynamicImage::ImageRgba8(base))
}
