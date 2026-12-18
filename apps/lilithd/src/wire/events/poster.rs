//! DS-48 event posters: the events plugin maps an event to slots, this renders them with
//! lilith-poster. Template: the default skin pack's `templates/poster.svg`, else the
//! built-in one. Fonts: the pack's TTF/OTF assets, else Echo's vendored OFL faces (never
//! a system scan). Colours: the pack tokens, as Echo's OG cards. One process-wide cache
//! keyed by content hash, so an edited event re-renders and nothing is fetched.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use lilith_poster::{Posters, Renderer, Size, DEFAULT};

/// Echo's OFL faces, the fallback when the pack ships no TTF/OTF.
const FALLBACK: [&[u8]; 2] = [
    include_bytes!("../../../../../crates/lilith-echo/fonts/atkinson-hyperlegible-400.ttf"),
    include_bytes!("../../../../../crates/lilith-echo/fonts/atkinson-hyperlegible-700.ttf"),
];

struct Kit {
    posters: Posters,
    template: String,
    palette: lilith_echo::Palette,
}

/// TrueType / OpenType magic (woff2 is the site's format; resvg needs sfnt).
fn sfnt(b: &[u8]) -> bool {
    matches!(b.get(..4), Some(b"\0\x01\0\0" | b"OTTO" | b"true"))
}

fn kit() -> &'static Kit {
    static KIT: OnceLock<Kit> = OnceLock::new();
    KIT.get_or_init(|| {
        let pack = crate::skin::fonts()
            .and_then(|f| crate::skin::pack(&f))
            .ok();
        let mut fonts: Vec<Vec<u8>> = pack
            .iter()
            .flat_map(|p| p.assets.values())
            .filter(|b| sfnt(b))
            .cloned()
            .collect();
        if fonts.is_empty() {
            fonts = FALLBACK.iter().map(|b| b.to_vec()).collect();
        }
        let template = pack
            .as_ref()
            .and_then(|p| p.templates.get("poster.svg").cloned())
            .unwrap_or_else(|| DEFAULT.to_string());
        Kit {
            posters: Posters::new(Renderer::new(&fonts)),
            template,
            palette: super::super::echo::palette(),
        }
    })
}

/// The PNG for `content` at `size` (`feed`, `story`, `a4`); `None` on an unknown size
/// or a failed render.
pub fn png(content: &BTreeMap<String, String>, size: &str) -> Option<Vec<u8>> {
    let size = Size::parse(size)?;
    let k = kit();
    let mut slots = content.clone();
    let p = &k.palette;
    for (name, v) in [
        ("bg", &p.bg),
        ("text", &p.text),
        ("muted", &p.muted),
        ("accent", &p.accent),
    ] {
        slots.entry(name.into()).or_insert_with(|| v.clone());
    }
    k.posters
        .png(&k.template, size, &slots)
        .ok()
        .map(|(_, b)| b.to_vec())
}
