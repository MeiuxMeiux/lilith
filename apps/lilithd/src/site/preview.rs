//! W7-04a draft preview and W7-05g wrapped pages: rendered through the site's engine,
//! skin, season and chrome by a throwaway [`Renderer`], so the site page cache is never
//! read or written and the nav check (which evicts on change) is not run. Worn with the
//! viewer's look.

use axum::extract::Request;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use lilith_plugin_content::blocks::lower_all;
use lilith_plugin_content::discover::menu;
use lilith_skin::render::{Page, Renderer, Site as SkinSite, SkinHtml};
use lilith_skin::Engine;
use serde_json::Value;

use super::Site;
use crate::skin::stamp::{resolve, Look};

impl Site {
    /// `blocks` titled `title` as a full site page (status 200), uncached.
    pub fn preview(&self, req: &Request, title: &str, blocks: &[Value]) -> Response {
        let (once, mut page) = match self.once(title) {
            Ok(v) => v,
            Err(e) => return crate::state::internal(e),
        };
        let embeds = self.embeds(); // DS-05
        page.blocks = lower_all(blocks, &self.render_cfg(embeds.clone()));
        match once.render_season(&page, self.season().as_ref()) {
            Ok(h) => {
                let mut res = self.wear(StatusCode::OK, &h, &self.look(req));
                super::embeds::frame(&mut res, &embeds);
                res
            }
            Err(e) => crate::state::internal(e),
        }
    }

    /// `body` titled `title` at `path` as a full site page with status `code`, uncached
    /// and `Cache-Control: no-store`. `body` must be server-rendered by lilith-skin and
    /// never user input (the [`SkinHtml`] type holds that line).
    #[cfg_attr(not(feature = "tickets"), allow(dead_code))]
    pub(crate) fn wrap(
        &self,
        head: &HeaderMap,
        code: StatusCode,
        (path, title): (&str, &str),
        body: &SkinHtml,
    ) -> Response {
        let (once, mut page) = match self.once(title) {
            Ok(v) => v,
            Err(e) => return crate::state::internal(e),
        };
        page.path = path.into();
        let mut res = match once.render_html(&page, self.season().as_ref(), body) {
            Ok(h) => self.wear(code, &h, &self.head_look(head)),
            Err(e) => return crate::state::internal(e),
        };
        let no = HeaderValue::from_static("no-store");
        res.headers_mut().insert(header::CACHE_CONTROL, no);
        res
    }

    fn head_look(&self, head: &HeaderMap) -> Look {
        let cookie = head.get(header::COOKIE).and_then(|v| v.to_str().ok());
        resolve(&self.store, &self.sessions, cookie)
    }

    /// A one-page renderer over the site's skin, and a page titled `title` with the nav.
    fn once(&self, title: &str) -> Result<(Renderer<&Engine>, Page), lilith_skin::SkinError> {
        let from = &self.renderer.site;
        let mut skin = SkinSite::new(&self.name, &self.origin, &from.islands_src)?;
        skin.css_href = from.css_href.clone();
        skin.opts = from.opts.clone();
        let items = self.store.read(|c| Ok(menu(c).unwrap_or_default()));
        let items = items.unwrap_or_default();
        let json = self.settings_json(); // DS-06
        let mut page = Page {
            path: "/".into(),
            title: title.into(),
            nav: self.site_nav(&json, items.clone()),
            ..Page::default()
        };
        let echo = self.plugins.is_enabled(lilith_echo::ID).unwrap_or(false);
        self.dress(&json, echo, &items).apply(&mut page);
        Ok((Renderer::new(&*self.renderer.engine, skin, 1), page))
    }
}
