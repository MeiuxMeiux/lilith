//! W6-06b: the Dantalion archive's Listen page, served by lilithd (not the plugin) so it
//! wears the visitor's skin and so only the host decides its CSP. `GET /dantalion/listen`
//! mounts li-player (tracks = `<data>/media/audio`, same origin: Web Audio silences
//! cross-origin media) and li-viz (vendored Vizeiux lite at /vendor/vizeiux/). Its
//! response alone carries [`ScriptEval`] ('unsafe-eval': butterchurn compiles presets with
//! `new Function`); every other page keeps the strict CSP. Gate: a session, Dantalion
//! enabled (else 404) and `dantalion.view`, read live. No inline script or style.

use std::path::Path;
use std::sync::Arc;

use axum::extract::{Path as UrlPath, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use lilith_auth::session::Session;
use lilith_kernel::http::ScriptEval;

use super::listen_files::{self as files, Web};
use super::listen_page::{body, esc};
use crate::state::AppState;

pub const PAGE: &str = "/dantalion/listen";
/// A plugin permission: registered when Dantalion is enabled (checked just above), so it is
/// passed as a runtime value, like the plugin host does (route_perms_lits covers core perms).
const VIEW: &str = "dantalion.view";
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
const CSS: &str = include_str!("listen.css");

#[derive(Clone)]
struct St {
    app: AppState,
    web: Arc<Web>,
    looks: Option<Arc<crate::ui::Looks>>,
}

/// The routes; `root` holds ui/kit/dist and vendor/vizeiux (`None` = neither served).
pub fn routes(app: AppState, root: Option<&Path>) -> Router {
    let web = Arc::new(root.map(Web::load).unwrap_or_default());
    let looks = crate::ui::Looks::new(app.store.clone()).ok().map(Arc::new);
    let st = St { app, web, looks };
    Router::new()
        .route(PAGE, get(page))
        .route("/dantalion/listen.css", get(css))
        .route("/dantalion/media/{name}", get(media))
        .route("/vendor/kit/{name}", get(kit))
        .route("/vendor/vizeiux/{*path}", get(viz))
        .with_state(st)
}

fn gate(st: &St, s: Option<&Session>) -> Result<(), StatusCode> {
    let s = s.ok_or(StatusCode::UNAUTHORIZED)?;
    if !st.app.plugins.is_enabled("dantalion").unwrap_or(false) {
        return Err(StatusCode::NOT_FOUND);
    }
    let plugin_perm = VIEW;
    let ok = st
        .app
        .store
        .read(|c| Ok(crate::perms::allowed(c, s.user, plugin_perm).unwrap_or(false)));
    ok.unwrap_or(false)
        .then_some(())
        .ok_or(StatusCode::FORBIDDEN)
}

async fn page(State(st): State<St>, s: Option<Extension<Session>>, h: HeaderMap) -> Response {
    let s = s.map(|Extension(s)| s);
    if let Err(code) = gate(&st, s.as_ref()) {
        return code.into_response();
    }
    let cookie = h.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let worn = st
        .looks
        .as_ref()
        .map(|l| l.wear(s.as_ref().map(|s| s.user), cookie));
    let kit = st.web.kit.as_ref().map(|k| k.0.as_str());
    let mut head = worn.as_ref().map(|w| w.links.clone()).unwrap_or_default();
    head += "<link rel=\"stylesheet\" href=\"/dantalion/listen.css\">";
    if let Some(k) = kit {
        head += &format!("<script src=\"/vendor/kit/{k}\" defer></script>");
    }
    let attrs = worn.map_or(String::new(), |w| {
        format!(
            " data-skin=\"{}\" data-theme=\"{}\"",
            esc(&w.skin),
            w.mode.as_str()
        )
    });
    let html = format!(
        "<!doctype html><html lang=\"en\"{attrs}><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Listen - Dantalion</title>{head}</head><body>{}</body></html>",
        body(&files::tracks(&st.app.data), kit)
    );
    let hd = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    let mut res = (hd, html).into_response();
    res.extensions_mut().insert(ScriptEval); // this page only
    res
}

async fn css() -> Response {
    let h = [
        (header::CONTENT_TYPE, "text/css; charset=utf-8"),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    (h, CSS).into_response()
}

async fn media(
    State(st): State<St>,
    s: Option<Extension<Session>>,
    UrlPath(name): UrlPath<String>,
    h: HeaderMap,
) -> Response {
    if let Err(code) = gate(&st, s.as_ref().map(|Extension(s)| s)) {
        return code.into_response();
    }
    let dir = st.app.data.join("media/audio");
    tokio::task::spawn_blocking(move || super::listen_media::audio(dir, &name, &h))
        .await
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn kit(State(st): State<St>, UrlPath(name): UrlPath<String>) -> Response {
    match st.web.kit.as_ref().filter(|k| k.0 == name) {
        Some((n, b)) => files::file(b, n, IMMUTABLE),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn viz(State(st): State<St>, UrlPath(path): UrlPath<String>) -> Response {
    match st.web.viz.get(&path) {
        Some(b) => files::file(b, &path, "public, max-age=86400"),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
