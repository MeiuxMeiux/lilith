//! Discover routes (mounted under `/p/content`): site and per-area feeds, sitemap,
//! rate-limited search (JSON) and tag pages. Per-area routes address a root-level area
//! by slug; nested areas get feeds through the API ([`super::Scope::Area`]).

use axum::extract::{Path, RawQuery, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use super::{visible, Discover, DiscoverError, Result, Scope};

fn reply(kind: &'static str, r: Result<String>) -> Response {
    match r {
        Ok(body) => ([(header::CONTENT_TYPE, kind)], body).into_response(),
        Err(DiscoverError::NoArea(_) | DiscoverError::NoNode(_)) => {
            StatusCode::NOT_FOUND.into_response()
        }
        Err(DiscoverError::BadTag(_)) => StatusCode::BAD_REQUEST.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn feed(d: &Discover, scope: &Scope, file: &str) -> Response {
    match file {
        "rss.xml" => reply("application/rss+xml; charset=utf-8", d.rss(scope)),
        "atom.xml" => reply("application/atom+xml; charset=utf-8", d.atom(scope)),
        "feed.json" => reply("application/feed+json; charset=utf-8", d.json_feed(scope)),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

fn area_id(d: &Discover, slug: &str) -> Result<String> {
    let all = d.read(visible)?;
    all.into_iter()
        .find(|e| e.kind == "area" && e.path == slug)
        .map(|e| e.id)
        .ok_or_else(|| DiscoverError::NoArea(slug.into()))
}

/// Percent-decode one query value (`+` is a space); invalid UTF-8 is replaced.
fn decode(v: &str) -> String {
    let b = v.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match (b[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => {
                out.push(x);
                i += 3;
            }
            (b'+', _) => (out.push(b' '), i += 1).1,
            (c, _) => (out.push(c), i += 1).1,
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The value of `q` in a raw query string.
pub fn query_q(raw: &str) -> String {
    raw.split('&')
        .find_map(|kv| kv.strip_prefix("q="))
        .map(decode)
        .unwrap_or_default()
}

async fn search(State(d): State<Discover>, RawQuery(raw): RawQuery) -> Response {
    if !d.window.admit() {
        return (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "60")]).into_response();
    }
    let q = query_q(raw.as_deref().unwrap_or(""));
    let cap = d.cfg().search_cap;
    let r = d
        .search(&q, cap)
        .map(|h| serde_json::to_string(&h).unwrap_or_else(|_| "[]".into()));
    reply("application/json", r)
}

/// The discover router (state applied).
pub fn router(d: Discover) -> Router {
    Router::new()
        .route(
            "/sitemap.xml",
            get(|State(d): State<Discover>| async move {
                reply("application/xml; charset=utf-8", d.sitemap())
            }),
        )
        .route("/search", get(search))
        .route(
            "/tag/{tag}",
            get(
                |State(d): State<Discover>, Path(t): Path<String>| async move {
                    reply("text/html; charset=utf-8", d.tag_page(&t))
                },
            ),
        )
        .route(
            "/area/{slug}/{file}",
            get(
                |State(d): State<Discover>, Path((slug, file)): Path<(String, String)>| async move {
                    match area_id(&d, &slug) {
                        Ok(id) => feed(&d, &Scope::Area(id), &file),
                        Err(e) => reply("text/plain", Err(e)),
                    }
                },
            ),
        )
        .route(
            "/{file}",
            get(
                |State(d): State<Discover>, Path(f): Path<String>| async move {
                    feed(&d, &Scope::Site, &f)
                },
            ),
        )
        .with_state(d)
}
