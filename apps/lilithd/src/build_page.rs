//! W8-06: `GET /build`, the Lilith edition card. Edition cards (Core/Site/Studio/Full) are
//! links, Full's add-ons are li-switches in a GET form, and the two-column receipt ("other
//! stack" vs "Lilith") is computed server-side by lilith-pricing from the product's own
//! price book, read at boot (REL-03, build_page_book.rs; no book = not mounted). Presets are
//! only a `/build` query, never a price. Dark while the book is unapproved: 404 unless signed
//! in with `settings.edit`. Approved: everyone sees only rows whose own status is approved
//! (`Offer::published`, review-2 P1). The "other stack" column shows only once the book and
//! its build rows are approved. No inline script or style; the kit bundle is the Listen one.

use std::path::Path;
use std::sync::Arc;

use axum::extract::{RawQuery, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use lilith_auth::session::Session;
use lilith_pricing::Offer;

use crate::state::AppState;

#[path = "build_page_book.rs"]
mod book;

pub const PAGE: &str = "/build";
const CSS: &str = include_str!("build_page.css");

#[derive(Clone)]
struct St {
    app: AppState,
    offer: Arc<Offer>,
    kit: Option<String>,
    looks: Option<Arc<crate::ui::Looks>>,
}

/// The routes (`web` = the root holding ui/kit/dist, for the li-switch bundle). No book
/// named in lilith.toml, or one that fails to decode, leaves `/build` unmounted.
pub fn routes(app: AppState, web: Option<&Path>) -> Router {
    let Some(offer) = book::load(&app.data) else {
        return Router::new();
    };
    // Approved book: the page is public, so it holds only the approved rows.
    let offer = Arc::new(if offer.meta.approved {
        offer.published()
    } else {
        offer
    });
    let kit = web.and_then(|w| crate::wire::listen_files::Web::load(w).kit.map(|k| k.0));
    let looks = crate::ui::Looks::new(app.store.clone()).ok().map(Arc::new);
    let st = St {
        app,
        offer,
        kit,
        looks,
    };
    Router::new()
        .route(PAGE, get(page))
        .route("/build.css", get(css))
        .with_state(st)
}

/// Unapproved book: only a signed-in `settings.edit` holder sees the page (others: 404).
fn visible(st: &St, s: Option<&Session>) -> bool {
    if st.offer.meta.approved {
        return !st.offer.edition.is_empty();
    }
    let Some(s) = s else { return false };
    st.app
        .store
        .read(|c| Ok(crate::perms::allowed(c, s.user, "settings.edit").unwrap_or(false)))
        .unwrap_or(false)
}

/// `edition=<id>` (default: the book's first edition) and repeated `m=<add-on id>`.
fn parse(o: &Offer, q: Option<&str>) -> (String, Vec<String>) {
    let first = o.edition.first().map_or("", |e| e.id.as_str());
    let (mut ed, mut picks) = (first.to_string(), Vec::new());
    for pair in q.unwrap_or("").split('&') {
        match pair.split_once('=') {
            Some(("edition", v)) => ed = v.to_string(),
            Some(("m", v)) if !v.is_empty() => picks.push(v.to_string()),
            _ => {}
        }
    }
    (ed, picks)
}

async fn page(
    State(st): State<St>,
    s: Option<Extension<Session>>,
    RawQuery(q): RawQuery,
    h: HeaderMap,
) -> Response {
    let s = s.map(|Extension(s)| s);
    if !visible(&st, s.as_ref()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let (ed, picks) = parse(&st.offer, q.as_deref());
    let Ok(r) = lilith_pricing::receipt(&st.offer, &ed, &picks) else {
        return (StatusCode::BAD_REQUEST, "unknown edition or add-on").into_response();
    };
    let cookie = h.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let worn = st
        .looks
        .as_ref()
        .map(|l| l.wear(s.as_ref().map(|s| s.user), cookie));
    let mut head = worn.as_ref().map(|w| w.links.clone()).unwrap_or_default();
    head += "<link rel=\"stylesheet\" href=\"/build.css\">";
    if let Some(k) = &st.kit {
        head += &format!("<script src=\"/vendor/kit/{k}\" defer></script>");
    }
    if !st.offer.meta.approved {
        head += "<meta name=\"robots\" content=\"noindex\">";
    }
    let attrs = worn.map_or(String::new(), |w| {
        let skin = crate::build_page_body::esc(&w.skin);
        format!(" data-skin=\"{skin}\" data-theme=\"{}\"", w.mode.as_str())
    });
    let body = crate::build_page_body::body(&st.offer, &r, &picks);
    let html = format!(
        "<!doctype html><html lang=\"en\"{attrs}><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Build - {}</title>{head}</head><body>{body}</body></html>",
        crate::build_page_body::esc(&st.offer.copy.public_name)
    );
    let hd = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (hd, html).into_response()
}

async fn css() -> Response {
    let h = [
        (header::CONTENT_TYPE, "text/css; charset=utf-8"),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    (h, CSS).into_response()
}
