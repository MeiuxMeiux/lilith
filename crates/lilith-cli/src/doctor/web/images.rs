//! The image probe: every <img src> and og:image must answer 200 with an image/* type.

use super::fetch::Fetcher;
use super::html::{attr, tags};
use super::meta::{abs, meta_value};
use crate::doctor::Check;
use url::Url;

/// Distinct image URLs probed per run; the rest are counted, not fetched.
pub const MAX_PROBES: usize = 40;

/// What the image probe saw: <img> count and the bytes the images declared.
#[derive(Debug, Default, Clone, Copy)]
pub struct Seen {
    pub images: u64,
    pub image_bytes: u64,
}

pub fn images(f: &Fetcher, base: &Url, html: &str) -> (Check, Seen) {
    let id = "images";
    let srcs: Vec<String> = tags(html, "img")
        .iter()
        .filter_map(|t| attr(t, "src").map(|s| s.trim().to_string()))
        .collect();
    let mut seen = Seen {
        images: srcs.len() as u64,
        image_bytes: 0,
    };
    let mut urls: Vec<Url> = Vec::new();
    let og = meta_value(html, "og:image").filter(|u| abs(u));
    for s in srcs.iter().chain(og.iter()) {
        if s.is_empty() || s.starts_with("data:") {
            continue;
        }
        if let Ok(u) = base.join(s) {
            if !urls.contains(&u) {
                urls.push(u);
            }
        }
    }
    let skipped = urls.len().saturating_sub(MAX_PROBES);
    let (mut broken, mut unsure) = (Vec::new(), Vec::new());
    for u in urls.iter().take(MAX_PROBES) {
        match f.head_or_get(u) {
            Ok(r) => {
                let ty = r.header("content-type").unwrap_or("").to_ascii_lowercase();
                if r.status == 200 && ty.starts_with("image/") {
                    let n = r.header("content-length").and_then(|v| v.parse().ok());
                    seen.image_bytes += n.unwrap_or(r.body.len() as u64);
                } else {
                    broken.push(format!("{u} ({} {ty})", r.status));
                }
            }
            Err(e) => unsure.push(format!("{u} ({e})")),
        }
    }
    let more = if skipped > 0 {
        format!("; {skipped} more not probed")
    } else {
        String::new()
    };
    let c = if !broken.is_empty() {
        Check::fail(
            id,
            format!("{} broken: {}{more}", broken.len(), list(&broken)),
            "serve each image with 200 and an image/* content-type, or fix its src",
        )
    } else if !unsure.is_empty() {
        Check::warn(
            id,
            format!("{} not verified: {}{more}", unsure.len(), list(&unsure)),
            "check these images by hand (redirect off-host or fetch refused)",
        )
    } else {
        Check::pass(
            id,
            format!(
                "{} image url(s) answer 200 image/*{more}",
                urls.len() - skipped
            ),
        )
    };
    (c, seen)
}

fn list(v: &[String]) -> String {
    let mut s = v.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    if v.len() > 5 {
        s.push_str(", ..");
    }
    s
}
