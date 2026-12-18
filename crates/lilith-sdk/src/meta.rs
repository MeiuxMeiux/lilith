//! W4-05 (Pheme): page metadata. A content type implements [`Metadata`] to be listed;
//! sitemaps, feeds and `llms.txt` take [`Listed`] rows, and a [`Listed`] can only be
//! made from a [`Metadata`] value, so an unimplemented type never reaches them:
//!
//! ```compile_fail
//! struct Draft;
//! let _ = lilith_sdk::meta::Listed::of(&Draft); // Draft does not implement Metadata
//! ```
//!
//! Times are epoch milliseconds, UTC. [`ld`] builds schema.org JSON-LD.

#[path = "meta_ld.rs"]
pub mod ld;
#[cfg(test)]
#[path = "meta_tests.rs"]
mod tests;

/// What a page is; picks its JSON-LD `@type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Page,
    Article,
    Collection,
    Person,
    Organization,
}

impl Kind {
    /// The schema.org type name.
    pub fn ld_type(self) -> &'static str {
        match self {
            Kind::Page => "WebPage",
            Kind::Article => "Article",
            Kind::Collection => "CollectionPage",
            Kind::Person => "Person",
            Kind::Organization => "Organization",
        }
    }
}

/// What every listable content type must say about itself.
pub trait Metadata {
    fn title(&self) -> &str;
    fn description(&self) -> &str;
    /// Site-relative path (`/a/b`) or an absolute `https://` URL.
    fn canonical(&self) -> String;
    fn published(&self) -> Option<i64>;
    fn updated(&self) -> Option<i64>;
    fn kind(&self) -> Kind;
    /// OG image path or URL; generation is somebody else's job.
    fn og_image(&self) -> Option<String> {
        None
    }
}

/// One listing row, frozen from a [`Metadata`] value (the only constructor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    title: String,
    description: String,
    canonical: String,
    published: Option<i64>,
    updated: Option<i64>,
    kind: Kind,
    og_image: Option<String>,
}

impl Listed {
    pub fn of<M: Metadata + ?Sized>(m: &M) -> Self {
        Self {
            title: m.title().into(),
            description: m.description().into(),
            canonical: m.canonical(),
            published: m.published(),
            updated: m.updated(),
            kind: m.kind(),
            og_image: m.og_image(),
        }
    }

    /// The canonical URL against `base` (`https://host`, no trailing slash).
    pub fn url(&self, base: &str) -> String {
        absolute(base, &self.canonical)
    }

    /// Newest of updated and published.
    pub fn lastmod(&self) -> Option<i64> {
        self.updated.max(self.published)
    }
}

impl Metadata for Listed {
    fn title(&self) -> &str {
        &self.title
    }
    fn description(&self) -> &str {
        &self.description
    }
    fn canonical(&self) -> String {
        self.canonical.clone()
    }
    fn published(&self) -> Option<i64> {
        self.published
    }
    fn updated(&self) -> Option<i64> {
        self.updated
    }
    fn kind(&self) -> Kind {
        self.kind
    }
    fn og_image(&self) -> Option<String> {
        self.og_image.clone()
    }
}

/// `path_or_url` made absolute against `base`.
pub fn absolute(base: &str, path_or_url: &str) -> String {
    if path_or_url.starts_with("https://") || path_or_url.starts_with("http://") {
        return path_or_url.into();
    }
    let base = base.trim_end_matches('/');
    format!("{base}/{}", path_or_url.trim_start_matches('/'))
}

/// Epoch milliseconds as `2026-11-19T03:53:00Z` (UTC, days-to-civil).
pub fn ld_date(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let (days, s) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let (h, mi, se) = (s / 3600, s / 60 % 60, s % 60);
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{se:02}Z")
}
