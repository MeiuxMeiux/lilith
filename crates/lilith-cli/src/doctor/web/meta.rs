//! Page metadata: title, description, canonical, Open Graph and twitter:card.

use super::html::{attr, tags, title};
use crate::doctor::Check;

pub fn abs(v: &str) -> bool {
    v.starts_with("https://") || v.starts_with("http://")
}

/// `<meta property|name=key content=..>` lookup (first non-empty wins).
pub fn meta_value(html: &str, key: &str) -> Option<String> {
    tags(html, "meta").into_iter().find_map(|t| {
        let k = attr(&t, "property").or(attr(&t, "name"))?;
        let v = attr(&t, "content")?.trim();
        (k.eq_ignore_ascii_case(key) && !v.is_empty()).then(|| v.to_string())
    })
}

pub fn meta(html: &str) -> Vec<Check> {
    let m = |k: &str| meta_value(html, k);
    let mut out = vec![match title(html) {
        Some(t) => Check::pass("meta.title", format!("<title> {t:?}")),
        None => Check::fail("meta.title", "no <title>", "add a <title> to the page head"),
    }];
    out.push(match m("description") {
        Some(_) => Check::pass("meta.description", "meta description present"),
        None => Check::warn(
            "meta.description",
            "no meta description",
            "add <meta name=\"description\" content=\"..\">",
        ),
    });
    let canon = tags(html, "link").into_iter().find_map(|t| {
        let rel = attr(&t, "rel")?;
        rel.split_whitespace()
            .any(|r| r.eq_ignore_ascii_case("canonical"))
            .then(|| attr(&t, "href").unwrap_or("").to_string())
    });
    out.push(match canon {
        Some(h) if abs(&h) => Check::pass("meta.canonical", format!("canonical {h}")),
        Some(h) => Check::warn(
            "meta.canonical",
            format!("canonical {h:?} is not absolute"),
            "use an absolute https:// canonical href",
        ),
        None => Check::warn(
            "meta.canonical",
            "no <link rel=\"canonical\">",
            "add <link rel=\"canonical\" href=\"https://..\">",
        ),
    });
    out.push(match (m("og:title"), m("og:url")) {
        (_, Some(u)) if !abs(&u) => Check::fail(
            "meta.og",
            format!("og:url {u:?} is not absolute"),
            "og:url must be an absolute https:// URL",
        ),
        (Some(_), Some(u)) => Check::pass("meta.og", format!("og:title and og:url {u}")),
        (t, _) => {
            let miss = if t.is_none() { "og:title" } else { "og:url" };
            Check::warn(
                "meta.og",
                format!("no {miss}"),
                format!("add <meta property=\"{miss}\" content=\"..\">"),
            )
        }
    });
    out.push(match m("og:image") {
        Some(u) if abs(&u) => Check::pass("meta.og_image", format!("og:image {u}")),
        Some(u) => Check::fail(
            "meta.og_image",
            format!("og:image {u:?} is not absolute"),
            "og:image must be an absolute https:// URL",
        ),
        None => Check::fail(
            "meta.og_image",
            "no og:image",
            "add <meta property=\"og:image\" content=\"https://..\">",
        ),
    });
    out.push(match m("twitter:card") {
        Some(c) => Check::pass("meta.twitter", format!("twitter:card {c}")),
        None => Check::warn(
            "meta.twitter",
            "no twitter:card",
            "add <meta name=\"twitter:card\" content=\"summary_large_image\">",
        ),
    });
    out
}
