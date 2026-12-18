//! Product head links from `brand/brand.toml` `[head]`: `icon`, `icon_fallback`,
//! `apple_touch_icon` and `manifest`, each a plain same-site path (`/...`). They ride on
//! every page's chrome into the head, so a product's own `page.html` wears them too. Read
//! with the rest of brand.toml at boot; a bad value is skipped with a warning; unset = none.

use std::sync::RwLock;

/// The (rel, path) pairs the last [`super::load`] found; empty until then.
static LINKS: RwLock<Vec<(String, String)>> = RwLock::new(Vec::new());

/// The product's head links (what every page's chrome carries).
pub fn links() -> Vec<(String, String)> {
    LINKS.read().map(|l| l.clone()).unwrap_or_default()
}

pub(super) fn set(links: Vec<(String, String)>) {
    if let Ok(mut l) = LINKS.write() {
        *l = links;
    }
}

/// The `[head]` links in brand.toml `text`, in file order; the first of a key wins.
pub fn parse(text: &str) -> Vec<(String, String)> {
    let (mut table, mut out, mut seen) = (String::new(), Vec::new(), Vec::new());
    for line in text.lines().map(str::trim) {
        if let Some(t) = line.strip_prefix('[') {
            table = t.trim_end_matches(']').trim().to_string();
            continue;
        }
        let Some((k, v)) = line.split_once('=').filter(|_| table == "head") else {
            continue;
        };
        let rel = match k.trim() {
            "icon" | "icon_fallback" => "icon",
            "apple_touch_icon" => "apple-touch-icon",
            "manifest" => "manifest",
            _ => continue,
        };
        if seen.contains(&k.trim()) {
            continue;
        }
        seen.push(k.trim());
        match super::plain(k.trim(), v, 200).and_then(path) {
            Ok(p) => out.push((rel.to_string(), p)),
            Err(e) => tracing::warn!("brand.toml [head] {e}"),
        }
    }
    out
}

/// A plain same-site path: one leading `/`, then `[A-Za-z0-9._/-]` only, no `..`.
fn path(p: String) -> Result<String, String> {
    let ok = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'/' | b'-');
    let same = p.starts_with('/') && !p.starts_with("//") && !p.contains("..");
    if same && p.bytes().all(ok) {
        Ok(p)
    } else {
        Err(format!("{p:?} is not a plain same-site path"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_head_paths_and_skips_odd_ones() {
        let text = "name = \"Nocturne\"\n[head]\nicon = \"/brand/favicon.svg\"\n\
            icon_fallback = \"/brand/icon-32.png\"\napple_touch_icon = \"/brand/icon-180.png\"\n\
            manifest = \"/site.webmanifest\"\ntheme = \"/x\"\n[footer]\nicon = \"/no.svg\"\n";
        let got = parse(text);
        let want = [
            ("icon", "/brand/favicon.svg"),
            ("icon", "/brand/icon-32.png"),
            ("apple-touch-icon", "/brand/icon-180.png"),
            ("manifest", "/site.webmanifest"),
        ];
        let want: Vec<_> = want
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        assert_eq!(got, want);
        assert!(parse("name = \"Nocturne\"\n").is_empty(), "unset = none");
        for bad in [
            "https://elsewhere.test/i.svg",
            "//elsewhere.test/i.svg",
            "/a/../b.svg",
            "/a b.svg",
            "javascript:x",
            "/a?b",
        ] {
            assert!(
                parse(&format!("[head]\nicon = \"{bad}\"\n")).is_empty(),
                "{bad}"
            );
        }
        assert!(
            parse("[head]\nicon = /bare.svg\n").is_empty(),
            "not a string"
        );
    }
}
