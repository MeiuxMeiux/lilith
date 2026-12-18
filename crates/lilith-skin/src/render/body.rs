//! Page assembly shared by both render paths, and [`SkinHtml`]: body HTML only this
//! crate can make, so a stray user `String` never compiles into a page body.

use super::{chrome, seo, Block, Page, Renderer, SeasonLink, Site};
use crate::{Engine, SkinError};
use serde::Serialize;
use std::borrow::Borrow;

/// HTML rendered (and escaped) by lilith-skin. Constructed only inside this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinHtml(String);

impl SkinHtml {
    pub(crate) fn new(html: String) -> Self {
        Self(html)
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A top-level block that renders an `<h1>`: a hero, a post header, or a (TextFx) heading at
/// level <= 1.
fn is_h1(b: &Block) -> bool {
    match b {
        Block::Hero { .. } | Block::Posts(super::posts::PostBlock::Head(_)) => true,
        Block::Heading { level, .. } | Block::TextFx { level, .. } => *level <= 1,
        _ => false,
    }
}

/// The page's block HTML; the page title leads as `<h1>` when no top-level block renders
/// one, so every page has exactly one (DOGFOOD-03).
pub(super) fn blocks(site: &Site, page: &Page) -> String {
    let mut out = String::new();
    if !page.blocks.iter().any(is_h1) {
        out = format!("<h1>{}</h1>", super::esc(&page.title));
    }
    for b in &page.blocks {
        out.push_str(&b.html_with(&site.opts));
    }
    out
}

#[derive(Serialize)]
pub(super) struct Ctx<'a> {
    title: &'a str,
    head: String,
    body: String,
    scripts: String,
    css: &'a str,
    header: String,
    footer: String,
    season_attr: String,
    season_link: String,
}

/// The `page.html` context for `page` around `body`; the islands module script only
/// when `island` or the header has one (an external same-origin file, never inline).
pub(super) fn ctx<'a>(
    site: &'a Site,
    page: &'a Page,
    s: Option<&SeasonLink>,
    body: String,
    island: bool,
) -> Ctx<'a> {
    let src = super::esc(&site.islands_src);
    let header = chrome::header(site, page);
    let island = island || header.contains("data-island="); // the nav sheet (DS-69)
    let portal = super::portal::link(&body); // right after the skin sheet, before a season overlay
    Ctx {
        title: &page.title,
        head: seo::head(site, page),
        body,
        scripts: if island {
            format!("<script type=\"module\" src=\"{src}\"></script>")
        } else {
            String::new()
        },
        css: &site.css_href,
        header,
        footer: chrome::footer(site, page),
        season_attr: s.map(SeasonLink::attr).unwrap_or_default()
            + &super::extras::motion_attr(page), // DS-92
        season_link: portal + &s.map(SeasonLink::link).unwrap_or_default(),
    }
}

impl<E: Borrow<Engine>> Renderer<E> {
    /// `page` (title, path, nav; its `blocks` are ignored) around `body`, never cached.
    /// `body` must be server-rendered by lilith-skin, never user input ([`SkinHtml`]).
    pub fn render_html(
        &self,
        page: &Page,
        s: Option<&SeasonLink>,
        body: &SkinHtml,
    ) -> Result<String, SkinError> {
        let island = body.0.contains("data-island=");
        let c = ctx(&self.site, page, s, body.0.clone(), island);
        self.engine.borrow().render("page.html", c)
    }
}
