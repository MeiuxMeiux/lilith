//! Page structure (W4-06b): heading outline, image alt attributes, and the sitemap.
//! No h1 or an <img> without alt fails; extra h1s, skipped levels and a missing sitemap warn.

use super::fetch::Fetcher;
use super::html::{attr, strip_comments, tags};
use crate::doctor::Check;
use url::Url;

/// Heading levels (1..=6) in document order; comments skipped.
pub fn levels(html: &str) -> Vec<u8> {
    let lower = strip_comments(html).to_ascii_lowercase();
    let b = lower.as_bytes();
    let mut out = Vec::new();
    for w in b.windows(4) {
        let end = w[3].is_ascii_whitespace() || w[3] == b'>' || w[3] == b'/';
        if w[0] == b'<' && w[1] == b'h' && (b'1'..=b'6').contains(&w[2]) && end {
            out.push(w[2] - b'0');
        }
    }
    out
}

pub fn headings(html: &str) -> Check {
    let id = "headings";
    let lv = levels(html);
    let h1 = lv.iter().filter(|l| **l == 1).count();
    let skip = lv
        .windows(2)
        .find(|w| w[1] > w[0] + 1)
        .map(|w| format!("h{} -> h{}", w[0], w[1]));
    match (h1, skip) {
        (0, _) => Check::fail(id, "no <h1>", "give the page exactly one <h1>"),
        (n, _) if n > 1 => Check::warn(
            id,
            format!("{n} <h1> elements"),
            "keep one <h1>; use <h2>.. for sections",
        ),
        (_, Some(s)) => Check::warn(
            id,
            format!("skipped heading level ({s})"),
            "step headings one level at a time",
        ),
        _ => Check::pass(id, format!("one <h1>, {} heading(s) in order", lv.len())),
    }
}

pub fn alt(html: &str) -> Check {
    let id = "images.alt";
    let imgs = tags(html, "img");
    let missing: Vec<String> = imgs
        .iter()
        .filter(|t| attr(t, "alt").is_none())
        .map(|t| {
            attr(t, "src")
                .unwrap_or("(no src)")
                .chars()
                .take(80)
                .collect()
        })
        .collect();
    if missing.is_empty() {
        Check::pass(id, format!("{} <img> with alt", imgs.len()))
    } else {
        Check::fail(
            id,
            format!(
                "{} <img> without alt: {}",
                missing.len(),
                missing.join(", ")
            ),
            "add alt text (alt=\"\" only for decorative images)",
        )
    }
}

pub fn sitemap(f: &Fetcher, base: &Url) -> Check {
    let id = "sitemap";
    let fix = "serve /sitemap.xml (a <urlset> of absolute URLs) and name it in robots.txt";
    let Ok(u) = base.join("/sitemap.xml") else {
        return Check::warn(id, "cannot build /sitemap.xml url", fix);
    };
    match f.get(&u) {
        Ok(r) if r.status == 200 => {
            let body = String::from_utf8_lossy(&r.body);
            if body.contains("<urlset") || body.contains("<sitemapindex") {
                Check::pass(id, format!("{u} 200, sitemap xml"))
            } else {
                Check::warn(id, format!("{u} 200 but no <urlset>/<sitemapindex>"), fix)
            }
        }
        Ok(r) => Check::warn(id, format!("{u} answered {}", r.status), fix),
        Err(e) => Check::warn(id, format!("{u}: {e}"), fix),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_outline() {
        assert_eq!(
            levels("<h1>a</h1><!-- <h2> --><h3 class=x>b</h3><hr><head>"),
            [1, 3]
        );
        let st = |h: &str| headings(h).status;
        assert_eq!(st("<h1>a</h1><h2>b</h2><h3>c</h3><h2>d</h2>"), "pass");
        assert_eq!(st("<h2>no top</h2>"), "fail");
        assert_eq!(st("<h1>a</h1><h1>b</h1>"), "warn");
        assert_eq!(st("<h1>a</h1><h3>b</h3>"), "warn");
    }

    #[test]
    fn alt_attribute_required_empty_allowed() {
        assert_eq!(
            alt(r#"<img src="a.png" alt="moon"><img src=b alt="">"#).status,
            "pass"
        );
        let c = alt(r#"<img src="a.png" alt="x"><img src="/b.png">"#);
        assert_eq!(c.status, "fail");
        assert!(c.detail.contains("/b.png"), "{}", c.detail);
    }
}
