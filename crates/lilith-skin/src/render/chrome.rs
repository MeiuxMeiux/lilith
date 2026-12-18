//! Site chrome around every page: a header (site name + main nav) and a footer. Links
//! are same-origin paths only (`/x`, never `//host` or a scheme); labels are escaped.
//! [`BASE_CSS`] styles them from `--li-*` tokens only and is served after the skin's
//! tokens as one stylesheet.

use super::url::esc;
use super::{Page, Site};
use crate::season::slug;

/// Layout for the chrome and blocks; reads tokens only (no raw colors).
/// `site.css`, the header nav sheet (`nav.css`), then the price card (`quote.css`). The member
/// portal islands' sheet is separate: [`super::portal`].
pub const BASE_CSS: &str = concat!(
    include_str!("site.css"),
    include_str!("nav.css"),
    include_str!("quote.css"),
);
#[path = "minify_css.rs"]
mod minify_css; // DS-99
pub use minify_css::minify_css;

/// [`BASE_CSS`] minified by build.rs (DS-100); what the skin sheet actually serves.
pub fn base_css() -> &'static str {
    include_str!(concat!(env!("OUT_DIR"), "/base.min.css"))
}

#[path = "nav.rs"]
mod nav;

/// `<header>` lives in [`nav`] (Menu control + small-screen sheet).
pub(super) use nav::header;
use nav::links;

/// Label of the footer "Report a problem" link (W7-05h).
pub const REPORT_LABEL: &str = "Report a problem";
/// The no-JS report page the footer link opens.
pub const REPORT_PATH: &str = "/p/tickets/new";

/// Percent-encode everything but RFC 3986 unreserved bytes (so `/` is `%2F`).
fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The report link for a page at `path` (its own path, never the request); none on
/// the report pages themselves.
fn report(path: &str) -> String {
    if path.starts_with("/p/tickets") {
        return String::new();
    }
    let href = format!("{REPORT_PATH}?from={}", enc(path));
    format!(
        "<a class=\"li-report-link\" href=\"{}\">{}</a>",
        esc(&href),
        esc(REPORT_LABEL)
    )
}

/// `<footer>`: the brand (else the site name), the blurb, the same links (keyboard and
/// small screens), the report link when the page asks, then the legal line. Copy is
/// plain text, escaped; an empty field leaves no element.
pub(super) fn footer(site: &Site, page: &Page) -> String {
    let items = links(&page.nav, "");
    let nav = if items.is_empty() {
        String::new()
    } else {
        format!("<nav aria-label=\"Footer\"><ul>{items}</ul></nav>")
    };
    let rep = if page.report_link {
        report(&page.path)
    } else {
        String::new()
    };
    let copy = |tag: &str, class: &str, text: &str| match text.trim() {
        "" => String::new(),
        t => format!("<{tag} class=\"{class}\">{}</{tag}>", esc(t)),
    };
    let (brand, blurb, legal) = super::extras::copy(site, page);
    let (blurb, legal) = (
        copy("p", "li-site-blurb", blurb),
        copy("small", "li-site-legal", legal),
    );
    let tail = super::extras::tail(page); // DS-06 socials + contact
    format!(
        "<footer class=\"li-site-footer\"><p>{}</p>{blurb}{nav}{tail}{rep}{legal}</footer>",
        esc(brand)
    )
}

/// A bare page (the curtain teaser) as rendered: no main nav, footer page links or
/// report link, since under the curtain each leads back to the teaser.
pub(super) fn strip(page: &Page) -> Option<Page> {
    if !page.bare {
        return None;
    }
    let chrome = super::Chrome {
        footer_links: Vec::new(),
        ..(*page.chrome).clone()
    };
    Some(Page {
        nav: Vec::new(),
        report_link: false,
        chrome: std::sync::Arc::new(chrome),
        ..page.clone()
    })
}

/// What the renderer needs for an active season: its id and the hashed sheet's href.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeasonLink {
    id: String,
    href: String,
}

impl SeasonLink {
    /// `href` must be a same-origin `/assets/season….css` path of safe characters.
    pub fn new(id: &str, href: &str) -> Option<Self> {
        let safe = href
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/.-_".contains(&b));
        let ok = slug(id)
            && safe
            && href.starts_with("/assets/season")
            && href.ends_with(".css")
            && !href.contains("..");
        ok.then(|| Self {
            id: id.into(),
            href: href.into(),
        })
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    /// Cache-key suffix: pages differ per season.
    pub(crate) fn key(s: Option<&Self>) -> String {
        s.map_or(String::new(), |s| format!("|{}", s.id))
    }
    pub(crate) fn attr(&self) -> String {
        format!(" data-season=\"{}\"", self.id)
    }
    pub(crate) fn link(&self) -> String {
        format!("<link rel=\"stylesheet\" href=\"{}\">", self.href)
    }
}
