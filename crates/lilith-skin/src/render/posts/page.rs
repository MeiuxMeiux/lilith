//! A post page's chrome around its body blocks: header, footer, head extras.
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{link, mins, tags, time, PostCard};
use crate::render::url::{esc, safe_href};

/// The page chrome. `url`, `feed` and `image` are absolute (the host's base URL).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PostPage {
    pub card: PostCard,
    /// RFC 3339 and `YYYY-MM-DD` of the last edit; shown only on a later day.
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub updated: String,
    /// `(href, title)` of the older and newer neighbours in the same area.
    #[serde(default)]
    pub prev: Option<(String, String)>,
    #[serde(default)]
    pub next: Option<(String, String)>,
    pub url: String,
    pub feed: String,
    #[serde(default)]
    pub image: Option<String>,
    pub site: String,
}

fn abs(u: &str) -> Option<String> {
    let ok = u.starts_with("https://") || u.starts_with("http://");
    safe_href(u).filter(|_| ok)
}

impl PostPage {
    /// `<header>`: title, date, updated date, reading time, tags, eager cover.
    pub fn header(&self) -> String {
        let c = &self.card;
        let upd = match !self.updated.is_empty() && self.updated != c.date {
            true => format!(
                " <span class=\"li-post-updated\">Updated {}</span>",
                time(&self.updated_at, &self.updated)
            ),
            false => String::new(),
        };
        let cover = c.cover.as_ref().map(|v| v.html(true)).unwrap_or_default();
        format!(
            "<header class=\"li-post-head\"><h1>{}</h1><p class=\"li-post-meta\">{}{upd} {}</p>{}{cover}</header>",
            esc(&c.title), time(&c.at, &c.date), mins(c.minutes), tags(&c.tags)
        )
    }

    /// `<footer>`: share card (permalink + feed) and prev/next by date.
    pub fn footer(&self) -> String {
        let side = |n: &Option<(String, String)>, rel: &str, label: &str| match n {
            Some((h, t)) => format!(
                "<li class=\"li-post-{rel}\"><span>{label}</span> {}</li>",
                link(h, rel, t)
            ),
            None => String::new(),
        };
        let nav = format!(
            "{}{}",
            side(&self.prev, "prev", "Older"),
            side(&self.next, "next", "Newer")
        );
        let nav = match nav.is_empty() {
            true => nav,
            false => format!(
                "<nav class=\"li-post-nav\" aria-label=\"More updates\"><ul>{nav}</ul></nav>"
            ),
        };
        let url = abs(&self.url).unwrap_or_default();
        let feed = abs(&self.feed)
            .map(|f| format!(" <a href=\"{}\">Follow the feed</a>", esc(&f)))
            .unwrap_or_default();
        format!(
            "<footer class=\"li-post-foot\"><aside class=\"li-share\"><p>Share this update</p>\
             <a class=\"li-share-url\" href=\"{0}\">{0}</a>{feed}</aside>{nav}</footer>",
            esc(&url)
        )
    }

    /// schema.org `Article` as JSON (absolute URLs only).
    pub fn article(&self) -> serde_json::Value {
        let c = &self.card;
        let mut v = json!({
            "@context": "https://schema.org", "@type": "Article",
            "headline": c.title, "datePublished": c.at,
            "dateModified": if self.updated_at.is_empty() { &c.at } else { &self.updated_at },
            "mainEntityOfPage": abs(&self.url),
            "publisher": {"@type": "Organization", "name": self.site},
            "keywords": c.tags.iter().map(|t| t.0.as_str()).collect::<Vec<_>>().join(", "),
        });
        if let Some(i) = self.image.as_deref().and_then(abs) {
            v["image"] = json!(i);
        }
        if !c.excerpt.is_empty() {
            v["description"] = json!(c.excerpt);
        }
        v
    }

    /// Head extras: feed alternate link, article meta, share card, JSON-LD data block.
    pub fn head(&self) -> String {
        let mut h = String::new();
        if let Some(f) = abs(&self.feed) {
            let t = format!("{} updates", self.site);
            h += &format!(
                "<link rel=\"alternate\" type=\"application/rss+xml\" title=\"{}\" href=\"{}\">",
                esc(&t),
                esc(&f)
            );
        }
        h += "<meta property=\"og:type\" content=\"article\">";
        h += &format!(
            "<meta property=\"article:published_time\" content=\"{}\">",
            esc(&self.card.at)
        );
        if !self.updated_at.is_empty() {
            h += &format!(
                "<meta property=\"article:modified_time\" content=\"{}\">",
                esc(&self.updated_at)
            );
        }
        for (t, _) in &self.card.tags {
            h += &format!("<meta property=\"article:tag\" content=\"{}\">", esc(t));
        }
        let card = if self.image.as_deref().and_then(abs).is_some() {
            "summary_large_image"
        } else {
            "summary"
        };
        h += &format!("<meta name=\"twitter:card\" content=\"{card}\">");
        let ld = self.article().to_string().replace('<', "\\u003c");
        h + &format!("<script type=\"application/ld+json\">{ld}</script>")
    }
}
