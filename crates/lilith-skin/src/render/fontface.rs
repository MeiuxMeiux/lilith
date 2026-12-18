//! Pack-shipped fonts on the page (DS-42): one `@font-face` per `[[font]]` with a same-origin
//! URL (`/assets/skin/<id>/<name>.woff2?v=<ver>`, the host serves it immutable), and the
//! lookup the host's route uses, which only ever answers files the manifest lists.
use crate::Pack;
use std::fmt::Write;

/// The served name of a `[[font]]` file (`assets/<name>.woff2` -> `<name>.woff2`).
fn served(file: &str) -> Option<&str> {
    file.strip_prefix("assets/")
        .filter(|n| n.ends_with(".woff2"))
}

/// The bytes of `name` when pack `p` ships it as a `[[font]]`; anything else is `None`.
pub fn font_asset<'a>(p: &'a Pack, name: &str) -> Option<&'a [u8]> {
    let fonts = &p.manifest.font_files;
    if !fonts.iter().any(|f| served(&f.file) == Some(name)) {
        return None;
    }
    p.assets.get(name).map(Vec::as_slice)
}

/// `@font-face` rules for every shipped font (empty when the pack ships none); `ver` maps
/// the file bytes to a cache-busting token so the URL can be cached immutably.
pub fn font_faces(p: &Pack, ver: impl Fn(&[u8]) -> String) -> String {
    let mut out = String::new();
    for f in &p.manifest.font_files {
        let Some(name) = served(&f.file) else {
            continue;
        };
        let Some(bytes) = font_asset(p, name) else {
            continue;
        };
        let _ = writeln!(
            out,
            "@font-face{{font-family:\"{fam}\";src:url(\"/assets/skin/{id}/{name}?v={v}\") \
             format(\"woff2\");font-display:swap}}",
            fam = f.family,
            id = p.manifest.id,
            v = ver(bytes),
        );
    }
    out
}

/// DD-42: the bytes and mime of `name` when pack `p` lists it in `[art]`; else `None`.
pub fn art_asset<'a>(p: &'a Pack, name: &str) -> Option<(&'a [u8], &'static str)> {
    let art = p.manifest.art.as_ref()?;
    let (_, mime) = art
        .slots()
        .filter_map(|(_, f)| crate::pack::artfile::served(f))
        .find(|(n, _)| *n == name)?;
    Some((p.assets.get(name)?.as_slice(), mime))
}

/// `:root{--li-art-<slot>:url(..)}` for every `[art]` slot (empty when none), versioned
/// like the fonts so the URL is cached immutably.
pub fn art_vars(p: &Pack, ver: impl Fn(&[u8]) -> String) -> String {
    let Some(art) = &p.manifest.art else {
        return String::new();
    };
    let mut out = String::new();
    for (slot, file) in art.slots() {
        let Some((name, _)) = crate::pack::artfile::served(file) else {
            continue;
        };
        let Some((bytes, _)) = art_asset(p, name) else {
            continue;
        };
        let id = &p.manifest.id;
        let _ = write!(
            out,
            "--li-art-{slot}:url(\"/assets/skin/{id}/{name}?v={}\");",
            ver(bytes)
        );
    }
    if out.is_empty() {
        return out;
    }
    format!(":root{{{out}}}\n")
}
