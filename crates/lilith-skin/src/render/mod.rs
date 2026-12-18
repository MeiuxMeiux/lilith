//! Public site renderer: typed blocks -> skin template -> full HTML, cached by tag.
mod block;
mod body;
pub mod booking; // DS-14
mod cache;
mod chrome;
pub mod coin; // DS-89
pub mod contact; // DS-20
mod events; // DS-10
mod exports; // the public re-exports
mod extras; // DS-06
mod facade;
mod flavors; // DS-24
mod fontface;
mod html;
mod links;
mod mixes; // DS-25
mod portal; // member portal islands' own sheet
pub mod posts; // updates list + post page chrome
pub mod quote; // price card
pub mod report;
mod seo;
pub mod subscribe; // OH-08 subscribe CTA
mod textfx;
mod url;
pub use exports::*;

use crate::{Engine, SkinError};
use std::{borrow::Borrow, sync::Arc};
use url::esc;

/// Product template for `page.html`; skins may override it. `<html>` and `<main>` carry the
/// page transition and scroll reveal islands (DS-80), so the islands script loads on every page.
pub const PAGE_TEMPLATE: &str = "<!doctype html><html lang=\"en\" data-island=\"motion-transition\"{{ season_attr|safe }}><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{{ title }}</title>{{ head|safe }}<link rel=\"stylesheet\" href=\"{{ css }}\">{{ season_link|safe }}</head><body><a class=\"li-skip\" href=\"#main\">Skip to content</a>{{ header|safe }}<main id=\"main\" tabindex=\"-1\" data-island=\"motion-reveal\">{{ body|safe }}</main>{{ footer|safe }}{{ scripts|safe }}</body></html>";
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub path: String,
    pub title: String,
    pub description: String,
    pub og_image: Option<String>,
    pub blocks: Vec<Block>,
    /// Content tags this page depends on; `publish(tag)` evicts it.
    pub tags: Vec<String>,
    /// Main nav as (same-origin href, label); rendered in the header and footer.
    pub nav: Vec<(String, String)>,
    /// Footer "Report a problem" link to `/p/tickets/new?from=<path>`; off by default, keyed.
    pub report_link: bool,
    /// The curtain teaser (UI review #3/#5): no nav, footer page links or report link; keyed.
    pub bare: bool,
    /// DS-06 settings chrome (name, footer copy, socials, contact, JSON-LD nodes).
    pub chrome: Arc<Chrome>,
}

#[derive(Debug)]
pub struct Site {
    pub name: String,
    /// Footer brand (BETA-SITE-02); empty = the footer shows `name`.
    pub brand: String,
    /// Footer blurb / legal line (FOOTER-COPY), plain text escaped on render; empty = omitted.
    pub footer_blurb: String,
    pub footer_legal: String,
    pub base_url: String,
    pub css_href: String,
    /// `/assets/islands.<hash>.js`, same-origin only.
    pub islands_src: String,
    pub og: Box<dyn OgImage>,
    /// Embed providers pages may frame; empty = embeds show their title only.
    pub opts: RenderOpts,
}

impl Site {
    pub fn new(name: &str, base_url: &str, islands_src: &str) -> Result<Self, SkinError> {
        let ok = base_url.starts_with("http://") || base_url.starts_with("https://");
        if !ok || !islands_src.starts_with("/assets/islands.") || !islands_src.ends_with(".js") {
            return Err(SkinError::Io("bad site base_url or islands_src".into()));
        }
        Ok(Self {
            name: name.into(),
            brand: String::new(),
            footer_blurb: String::new(),
            footer_legal: String::new(),
            base_url: base_url.trim_end_matches('/').into(),
            css_href: "/assets/skin.css".into(),
            islands_src: islands_src.into(),
            og: Box::new(NoOgImage),
            opts: RenderOpts::default(),
        })
    }
}

/// `E` is `&Engine` for a scoped renderer or `Arc<Engine>` for one held in server state.
#[derive(Debug)]
pub struct Renderer<E: Borrow<Engine>> {
    pub engine: E,
    pub site: Site,
    cache: PageCache,
}

impl<E: Borrow<Engine>> Renderer<E> {
    pub fn new(engine: E, site: Site, cache_cap: usize) -> Self {
        Self {
            engine,
            site,
            cache: PageCache::new(cache_cap),
        }
    }

    pub fn render(&self, page: &Page) -> Result<Arc<str>, SkinError> {
        self.render_season(page, None)
    }

    /// As [`Self::render`], plus `data-season` on `<html>` and the season sheet link.
    pub fn render_season(
        &self,
        page: &Page,
        s: Option<&SeasonLink>,
    ) -> Result<Arc<str>, SkinError> {
        let rep = if page.report_link { "|report" } else { "" };
        let bare = if page.bare { "|bare" } else { "" };
        let skin = self.engine.borrow().active_id() + &SeasonLink::key(s) + rep + bare;
        if let Some(hit) = self.cache.get(&page.path, &skin) {
            return Ok(hit);
        }
        let stripped = chrome::strip(page);
        let page = stripped.as_ref().unwrap_or(page);
        let ctx = body::ctx(&self.site, page, s, body::blocks(&self.site, page), true);
        let html: Arc<str> = self.engine.borrow().render("page.html", ctx)?.into();
        self.cache
            .put(&page.path, &skin, html.clone(), page.tags.clone());
        Ok(html)
    }

    /// Content published under `tags`: evict dependent pages, return the count.
    pub fn publish(&self, tags: &[&str]) -> usize {
        self.cache.publish(tags)
    }

    pub fn cached(&self) -> usize {
        self.cache.len()
    }

    pub fn sitemap(&self, entries: &[SitemapEntry]) -> String {
        sitemap_xml(&self.site, entries)
    }
}
