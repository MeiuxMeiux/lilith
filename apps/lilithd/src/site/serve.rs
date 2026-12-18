//! Serving one site request: lookup (with cache eviction on change) and the 404 page.

use axum::http::StatusCode;
use axum::response::Response;
use lilith_plugin_content::blocks::{lower_all, SkinBlock};
use lilith_plugin_content::discover::{body, doc, menu, visible};
use lilith_skin::render::Page;
use lilith_skin::SeasonLink;

use super::chrome::Dress;
use super::{Site, HOME};
use crate::skin::stamp::Look;
#[cfg(feature = "coin")]
use crate::wire::coin::fill as coin; // DS-90: coin blocks get their public face
#[cfg(feature = "events")]
use crate::wire::events::fill; // DS-10: event lists get live cards
mod posts; // OH-06: post_list cards, post header/footer

/// Cache tag every page carries: a nav change re-renders them all.
pub(super) const NAV_TAG: &str = "nav";

impl Site {
    pub(super) fn serve(&self, path: &str, query: &str, look: &Look, bare: bool) -> Response {
        let (nav, embeds, dress) = match self.nav() {
            Ok(n) => n,
            Err(e) => return crate::state::internal(e),
        };
        let season = self.season(); // W6-07c: None renders exactly as before
        match self.lookup((path, query, bare), nav.clone(), (&embeds, &dress)) {
            Ok(Some(page)) => match self.renderer.render_season(&page, season.as_ref()) {
                Ok(h) => {
                    let mut res = self.bot_page(h, path, look); // DS-14
                    super::embeds::frame(&mut res, &embeds); // DS-05
                    super::embeds::widget(&mut res, &page.blocks); // DS-25
                    res
                }
                Err(e) => crate::state::internal(e),
            },
            Ok(None) => self.not_found(nav, (look, &dress), season.as_ref()),
            Err(e) => crate::state::internal(e),
        }
    }

    /// W7-05h: the footer report link shows when tickets is compiled in and enabled,
    /// read live; the flag is part of the page cache key, so a toggle needs no eviction.
    pub(super) fn report_on(&self) -> bool {
        cfg!(feature = "tickets") && self.plugins.is_enabled("tickets").unwrap_or(false)
    }

    /// The main nav, echo's on/off (og:image) and the embed providers, live; a change evicts every cached page (all carry the `nav` tag).
    pub(super) fn nav(&self) -> Result<super::embeds::Nav, String> {
        let items = self
            .store
            .read(|c| Ok(menu(c).unwrap_or_default()))
            .map_err(|e| e.to_string())?;
        let json = self.settings_json(); // DS-06: nav order/hidden + chrome
        let mut last = self
            .menu
            .lock()
            .map_err(|_| "site menu poisoned".to_string())?;
        let echo = self.plugins.is_enabled(lilith_echo::ID).unwrap_or(false);
        // the whole menu, not the header nav: a nav-hidden footer page evicts too (OH-29)
        let now = (items, echo, json);
        if *last != now {
            self.renderer.publish(&[NAV_TAG]);
            *last = now.clone();
        }
        let dress = self.dress(&now.2, echo, &now.0);
        let nav = self.site_nav(&now.2, now.0);
        Ok((nav, super::embeds::parse(&now.2), dress))
    }

    /// The page for a visible node at `path`, evicting its cache entry when it changed.
    fn lookup(
        &self,
        (path, query, bare): (&str, &str, bool),
        nav: Vec<(String, String)>,
        (embeds, dress): (&[String], &Dress),
    ) -> Result<Option<Page>, String> {
        let found = self.store.read(|c| {
            let Some(e) = visible(c)
                .ok()
                .and_then(|v| v.into_iter().find(|e| e.path == path))
            else {
                return Ok(None);
            };
            let (rev, blocks) = body(c, &e.id).ok().flatten().unwrap_or((0, Vec::new()));
            let summary = doc(c, &e.id).map(|d| d.0).unwrap_or_default();
            Ok(Some((e, rev, dress.gate(blocks), summary))) // OH-33
        });
        let Some((e, rev, blocks, summary)) = found.map_err(|e| e.to_string())? else {
            return Ok(None);
        };
        let tag = format!("node:{}", e.id);
        let version = format!("{}:{rev}", e.updated);
        let mut seen = self.seen.lock().map_err(|_| "site cache poisoned")?;
        let old = seen.insert(path.to_string(), version.clone());
        if old.is_some_and(|v| v != version) {
            self.renderer.publish(&[&tag]);
        }
        let url = format!("/{}", if path == HOME { "" } else { path });
        let mut page = Page {
            path: url,
            title: e.title.clone(),
            description: summary,
            blocks: lower_all(&blocks, &self.render_cfg(embeds.to_vec())),
            tags: vec![tag, NAV_TAG.into()],
            nav,
            report_link: self.report_on(),
            bare,
            ..Page::default()
        };
        #[cfg(feature = "events")]
        if fill::fill_page(&self.store, &self.plugins, &mut page, &self.name) {
            self.renderer.publish(&[fill::TAG]);
        }
        #[cfg(feature = "coin")]
        if coin::fill_page(&self.store, &self.plugins, &mut page) {
            self.renderer.publish(&[coin::TAG]);
        }
        dress.apply(&mut page);
        self.fill_posts(&mut page, &e, &blocks, query); // OH-06
        Ok(Some(page))
    }

    fn not_found(
        &self,
        nav: Vec<(String, String)>,
        (look, dress): (&Look, &Dress),
        s: Option<&SeasonLink>,
    ) -> Response {
        let mut page = Page {
            path: "/404".into(),
            title: "Not found".into(),
            blocks: vec![SkinBlock::Heading {
                level: 1,
                text: "Not found".into(),
            }],
            tags: vec![NAV_TAG.into()],
            nav,
            report_link: self.report_on(),
            ..Page::default()
        };
        dress.apply(&mut page);
        match self.renderer.render_season(&page, s) {
            Ok(h) => self.wear(StatusCode::NOT_FOUND, &h, look),
            Err(e) => crate::state::internal(e),
        }
    }
}
