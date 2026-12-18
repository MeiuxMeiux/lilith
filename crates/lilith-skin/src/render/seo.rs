//! SEO: head tags, OG image hook, JSON-LD, sitemap.xml.
use super::url::{esc, site_path};
use super::{Page, Site};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Hook for an OG image URL; generation is somebody else's job (never done here).
pub trait OgImage: Send + Sync + std::fmt::Debug {
    fn og_image(&self, page: &Page) -> Option<String>;
}

#[derive(Debug)]
pub struct NoOgImage;
impl OgImage for NoOgImage {
    fn og_image(&self, _: &Page) -> Option<String> {
        None
    }
}

pub fn absolute(site: &Site, path_or_url: &str) -> String {
    if path_or_url.starts_with("http://") || path_or_url.starts_with("https://") {
        path_or_url.to_string()
    } else {
        format!("{}/{}", site.base_url, path_or_url.trim_start_matches('/'))
    }
}

pub fn canonical(site: &Site, page: &Page) -> String {
    absolute(site, &page.path)
}

pub fn jsonld(site: &Site, page: &Page) -> Value {
    let base = json!({
        "@context": "https://schema.org",
        "@type": "WebPage",
        "name": page.title,
        "description": page.description,
        "url": canonical(site, page),
        "isPartOf": {"@type": "WebSite", "name": site.name, "url": site.base_url},
    });
    super::extras::graph(base, page) // DS-06: identity + WebSite nodes
}

fn meta(k: &str, name: &str, v: &str) -> String {
    format!("<meta {k}=\"{name}\" content=\"{}\">", esc(v))
}

pub fn head(site: &Site, page: &Page) -> String {
    let url = canonical(site, page);
    let mut h = vec![
        meta("name", "description", &page.description),
        format!("<link rel=\"canonical\" href=\"{}\">", esc(&url)),
        meta("property", "og:title", &page.title),
        meta("property", "og:description", &page.description),
        meta("property", "og:type", "website"),
        meta("property", "og:url", &url),
        meta("property", "og:site_name", &site.name),
    ];
    let img = page.og_image.clone().or_else(|| site.og.og_image(page));
    let card = if img.is_some() {
        "summary_large_image"
    } else {
        "summary"
    };
    if let Some(i) = img {
        h.push(meta("property", "og:image", &absolute(site, &i)));
    }
    h.push(meta("name", "twitter:card", card));
    h.extend(links(page));
    // `<` escaped so the data block can never close itself; not executable, CSP-neutral.
    let ld = jsonld(site, page).to_string().replace('<', "\\u003c");
    h.push(format!(
        "<script type=\"application/ld+json\">{ld}</script>"
    ));
    h.concat()
}

/// The product's icon / manifest links: known rels, plain same-site paths only.
fn links(page: &Page) -> impl Iterator<Item = String> + '_ {
    let rel = |r: &str| matches!(r, "icon" | "apple-touch-icon" | "manifest");
    let plain = |p: &str| site_path(p) && !p.contains(['"', '\'', '<', '>', ' ']);
    let links = page.chrome.head_links.iter();
    links
        .filter(move |(r, p)| rel(r) && plain(p))
        .map(|(r, p)| {
            let t = match p.rsplit_once('.').map(|x| x.1) {
                Some("svg") => " type=\"image/svg+xml\"",
                Some("png") => " type=\"image/png\"",
                _ => "",
            };
            format!("<link rel=\"{r}\" href=\"{}\"{t}>", esc(p))
        })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SitemapEntry {
    pub path: String,
    pub lastmod: Option<String>,
}

pub const SITEMAP_MAX: usize = 50_000;

pub fn sitemap_xml(site: &Site, entries: &[SitemapEntry]) -> String {
    let mut x = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for e in entries.iter().take(SITEMAP_MAX) {
        x.push_str(&format!(
            "<url><loc>{}</loc>",
            esc(&absolute(site, &e.path))
        ));
        if let Some(l) = &e.lastmod {
            x.push_str(&format!("<lastmod>{}</lastmod>", esc(l)));
        }
        x.push_str("</url>\n");
    }
    x.push_str("</urlset>\n");
    x
}
