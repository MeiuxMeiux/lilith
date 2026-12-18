//! The render module's public re-exports (split from `mod.rs` to keep it short).
pub use super::block::{
    Block, Img, Link, Mark, RenderOpts, Span, MARQUEE_MAX_ITEM, MARQUEE_MAX_ITEMS, MAX_DEPTH,
};
pub use super::body::SkinHtml;
pub use super::cache::PageCache;
pub use super::chrome::{base_css, minify_css, SeasonLink, BASE_CSS, REPORT_LABEL, REPORT_PATH};
pub use super::events::{EventCard, EventList, Mode as EventMode, MAX_EVENTS};
pub use super::extras::Chrome;
pub use super::facade::Facade;
pub use super::flavors::{skin_id_ok, Flavor, FlavorGallery, MAX_FLAVORS};
pub use super::fontface::{art_asset, art_vars, font_asset, font_faces};
pub use super::links::{LinkItem, LinksError, LinksHtml};
pub use super::links::{LINKS_MAX_ITEMS, LINKS_MAX_LABEL, LINKS_MAX_NOTE};
pub use super::mixes::{cover_ok, genre_key, Mix, MixList, MAX_GENRES, MAX_MIXES};
pub use super::portal::{portal_css, portal_href, portal_page, PORTAL_CSS, PORTAL_ISLANDS};
pub use super::seo::{jsonld, sitemap_xml, NoOgImage, OgImage, SitemapEntry};
pub use super::textfx::{TEXTFX_EFFECTS, TEXTFX_MAX_CHAIN, TEXTFX_MAX_TEXT};
pub use super::url::{safe_href, safe_src, site_path};
