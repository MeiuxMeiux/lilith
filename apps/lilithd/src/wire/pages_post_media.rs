//! OH-07 cover from the media library: a live image becomes the skin's Cover JSON
//! {media, src, alt, width, height, srcset, focus}; media compiled out or off = no cover.

use serde_json::Value;

#[cfg(feature = "media")]
pub(super) type Lib = Option<lilith_plugin_media::Library>;
#[cfg(not(feature = "media"))]
pub(super) type Lib = Option<()>;

#[cfg(feature = "media")]
pub(super) fn lib(b: &crate::Booted) -> Lib {
    crate::wire::media::library(&b.state.store, &b.loaded).ok()
}

#[cfg(not(feature = "media"))]
pub(super) fn lib(_: &crate::Booted) -> Lib {
    None
}

/// The stored cover for library item `id` with `alt`, or `None` (not a live image).
#[cfg(feature = "media")]
pub(super) fn cover(lib: &Lib, on: bool, id: &str, alt: &str) -> Option<Value> {
    use lilith_plugin_media::src;
    use serde_json::json;
    let lib = lib.as_ref().filter(|_| on)?;
    let item = lib.get(id).ok().filter(|i| i.mime.starts_with("image/"))?;
    let vars = lib.variants(id).ok()?;
    let orig = vars.iter().find(|v| v.name.starts_with("orig."))?;
    let srcset: Vec<(String, u32)> = vars
        .iter()
        .filter(|v| !v.name.starts_with("orig.") && v.width > 0)
        .map(|v| (src(id, &v.name), v.width))
        .collect();
    let (w, h) = (item.width.max(orig.width), item.height.max(orig.height));
    Some(json!({
        "media": id, "src": src(id, &orig.name), "alt": alt,
        "width": w, "height": h, "srcset": srcset, "focus": focus(&item.meta),
    }))
}

#[cfg(feature = "media")]
fn focus(m: &lilith_plugin_media::Meta) -> (u8, u8) {
    let pct = |f: f64| (f * 100.0).round().clamp(0.0, 100.0) as u8;
    (pct(m.focal_x), pct(m.focal_y))
}

#[cfg(not(feature = "media"))]
pub(super) fn cover(_: &Lib, _: bool, _: &str, _: &str) -> Option<Value> {
    None
}
