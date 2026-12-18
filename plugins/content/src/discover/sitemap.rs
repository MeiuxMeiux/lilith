//! sitemap.xml: every visible node (published, all ancestors published) with its
//! `lastmod`, ordered by slug path; capped at the protocol's 50,000 URLs.

use super::xml::Xml;
use super::{date, visible, Discover, Result};

/// Most URLs in one sitemap (sitemaps.org limit).
pub const MAX_URLS: usize = 50_000;

impl Discover {
    /// The sitemap document.
    pub fn sitemap(&self) -> Result<String> {
        let base = &self.cfg().base;
        let all = self.read(visible)?;
        let mut x = Xml::new();
        x.open(
            "urlset",
            &[("xmlns", "http://www.sitemaps.org/schemas/sitemap/0.9")],
        );
        for e in all.iter().take(MAX_URLS) {
            x.open("url", &[]);
            x.leaf("loc", &[], &base.page(&e.path));
            x.leaf("lastmod", &[], &date::rfc3339(e.updated));
            x.close();
        }
        Ok(x.finish())
    }
}
