//! OH-08c: the mail plugin's public subscribe page, and its one success answer (real or
//! faked by the guard, so both stay alike), wear the site chrome: the host lifts the
//! plugin page's `<main>` into a site page rendered for the visitor's look. The plugin's
//! own headers stand (CSP and the rest); the answer is `no-store` (a nonce is good once).
//! Content off, a non-200 or a page without `<main>`: the plugin's answer as it was.
//! NIGHT-LILITH-07: funnel steps (`/p/funnels/{slug}[/{pos}]`, GET + capture POST) too.

use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::Response;
use axum::Router;
use lilith_plugin_content::blocks::SkinBlock;
use lilith_skin::render::Page;

use super::serve::NAV_TAG;
use super::Site;
use crate::skin::stamp::Look;

/// The plugin page the host dresses (mount + form path).
pub const PATH: &str = "/p/mail/lists/subscribe";
const MAX_BODY: usize = 64 * 1024;

/// The subscribe page and public funnel steps (never funnels admin, ping or hooks).
fn dressable(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/p/funnels/") else {
        return path == PATH;
    };
    let seg: Vec<&str> = rest.split('/').collect();
    let named = !matches!(seg[0], "" | "admin" | "ping" | "hooks");
    named && (seg.len() == 1 || (seg.len() == 2 && seg[1].parse::<i64>().is_ok()))
}

/// `app` with the subscribe page (GET) and its answer (POST) dressed by `site`.
pub fn wrap(site: Arc<Site>, app: Router) -> Router {
    app.layer(from_fn_with_state(site, dress))
}

async fn dress(State(site): State<Arc<Site>>, req: Request, next: Next) -> Response {
    let m = req.method();
    let path = req.uri().path().to_string();
    let hit = dressable(&path) && (m == Method::GET || m == Method::POST);
    if !hit || !site.plugins.is_enabled("content").unwrap_or(false) {
        return next.run(req).await;
    }
    let look = site.look(&req);
    let res = next.run(req).await;
    let html = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|t| t.starts_with("text/html"));
    if res.status() != StatusCode::OK || !html {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
        return crate::state::internal("subscribe page body");
    };
    let text = String::from_utf8_lossy(&bytes);
    let Some((title, main)) = lift(&text) else {
        return Response::from_parts(parts, Body::from(bytes));
    };
    let worn = match site.dressed((title, main, vec![]), &look, &path) {
        Ok(r) => r,
        Err(e) => return crate::state::internal(e),
    };
    let (worn, page) = worn.into_parts();
    for c in worn.headers.get_all(header::SET_COOKIE) {
        parts.headers.append(header::SET_COOKIE, c.clone());
    }
    parts.headers.remove(header::CONTENT_LENGTH);
    let no = HeaderValue::from_static("no-store");
    parts.headers.insert(header::CACHE_CONTROL, no);
    Response::from_parts(parts, page)
}

/// The plugin page's `<title>` text and the inside of its `<main>`.
fn lift(html: &str) -> Option<(&str, &str)> {
    let between = |open: &str, close: &str| {
        let i = html.find(open)? + open.len();
        Some(&html[i..i + html[i..].find(close)?])
    };
    Some((
        between("<title>", "</title>")?,
        between("<main>", "</main>")?,
    ))
}

impl Site {
    /// A site page at `path` titled `title`, `main` then `blocks` in its `<main>`, worn as `look`.
    pub(crate) fn dressed(
        &self,
        (title, main, blocks): (&str, &str, Vec<SkinBlock>),
        look: &Look,
        path: &str,
    ) -> Result<Response, String> {
        let (nav, _, dress) = self.nav()?;
        let mut page = Page {
            path: path.into(),
            title: title.into(),
            blocks,
            tags: vec![NAV_TAG.into()],
            nav,
            report_link: self.report_on(),
            ..Page::default()
        };
        dress.apply(&mut page);
        let h = self
            .renderer
            .render_season(&page, self.season().as_ref())
            .map_err(|e| e.to_string())?;
        let at = h
            .find("<main")
            .and_then(|i| Some(i + h[i..].find('>')? + 1));
        let at = at.ok_or("site page without <main>")?;
        let h = format!("{}{main}{}", &h[..at], &h[at..]);
        Ok(self.wear(StatusCode::OK, &h, look))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn lifts_title_and_main_or_nothing() {
        let p = "<html><head><title>Subscribe</title></head><body><main><h1>S</h1></main>";
        assert_eq!(super::lift(p), Some(("Subscribe", "<h1>S</h1>")));
        assert_eq!(super::lift("<title>x</title><p>no main</p>"), None);
    }

    #[test]
    fn dresses_subscribe_and_funnel_steps_only() {
        let yes = [
            "/p/mail/lists/subscribe",
            "/p/funnels/launch",
            "/p/funnels/launch/2",
        ];
        let no = [
            "/p/funnels/admin/launch",
            "/p/funnels/ping",
            "/p/funnels/a/b",
            "/p/x/y",
        ];
        assert!(yes.iter().all(|p| super::dressable(p)));
        assert!(!no.iter().any(|p| super::dressable(p)));
    }
}
