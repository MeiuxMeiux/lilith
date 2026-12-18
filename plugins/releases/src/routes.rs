//! Public routes (mounted under `/p/releases`): the downloads page, the unlock POST
//! (host-guarded by Anansi; refused codes are charged per client and grant mints
//! are hard-capped per hour, see `strikes`), grant-gated downloads of
//! artifacts the channels serve right now, and the install help page.

use axum::body::to_bytes;
use axum::extract::{Path, Request, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;

use crate::model::CHANNELS;
use crate::page;
use crate::stream::retry;
use crate::{Error, Wired as Releases};

/// The channel the public page shows.
pub const PAGE_CHANNEL: &str = "beta";
const MAX_BODY: usize = 8 * 1024;
const HTML: &str = "text/html; charset=utf-8";

fn html(code: StatusCode, body: String) -> Response {
    let h = [
        (header::CONTENT_TYPE, HTML),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (code, h, body).into_response()
}

/// Percent-decode one form value (`+` is a space); invalid UTF-8 is replaced.
pub fn decode(v: &str) -> String {
    let b = v.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match (b[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => (out.push(x), i += 3).1,
            (b'+', _) => (out.push(b' '), i += 1).1,
            (c, _) => (out.push(c), i += 1).1,
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

async fn landing(State(r): State<Releases>, req: Request) -> Response {
    match r.shelf.current(PAGE_CHANNEL) {
        Ok(cur) => html(
            StatusCode::OK,
            page::locked(cur.as_ref(), req.headers(), false),
        ),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// A refused code costs the client a strike; a good one costs nothing (R1). A mint
/// over the hourly grant cap is 429 with no row written (R6).
async fn unlock(State(r): State<Releases>, req: Request) -> Response {
    let who = r.shelf.client(&req);
    if let Some(ms) = r.shelf.blocked(who) {
        return retry(StatusCode::TOO_MANY_REQUESTS, ms.div_ceil(1000));
    }
    let headers = req.headers().clone();
    let Ok(body) = to_bytes(req.into_body(), MAX_BODY).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    let body = String::from_utf8_lossy(&body);
    let code = body
        .split('&')
        .find_map(|kv| kv.strip_prefix("code="))
        .map(decode)
        .unwrap_or_default();
    let Ok(cur) = r.shelf.current(PAGE_CHANNEL) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    match r.shelf.unlock(&code) {
        Ok(Some(g)) => html(StatusCode::OK, page::unlocked(cur.as_ref(), &g)),
        Ok(None) => {
            r.shelf.strike(who);
            let page = page::locked(cur.as_ref(), &headers, true);
            html(StatusCode::FORBIDDEN, page)
        }
        Err(Error::Saturated(secs)) => retry(StatusCode::TOO_MANY_REQUESTS, secs),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The file name of `sha` in a release some channel serves now, if any.
fn served(r: &Releases, sha: &str) -> Option<String> {
    CHANNELS.iter().find_map(|ch| {
        let cur = r.shelf.current(ch).ok()??;
        cur.artifacts
            .into_iter()
            .find(|a| a.sha256 == sha)
            .map(|a| a.file_name)
    })
}

async fn download(
    State(r): State<Releases>,
    Path((grant, sha)): Path<(String, String)>,
) -> Response {
    let missing = || StatusCode::NOT_FOUND.into_response();
    let (Some(files), Ok(true)) = (r.files.clone(), r.shelf.grant_ok(&grant)) else {
        return missing();
    };
    let Some(name) = served(&r, &sha) else {
        return missing();
    };
    let Ok(permit) = r.slots.clone().try_acquire_owned() else {
        return retry(StatusCode::SERVICE_UNAVAILABLE, 30);
    };
    let Ok(Some((file, len))) = tokio_blocking(move || files.open(&sha)).await else {
        return missing();
    };
    let disp = format!("attachment; filename=\"{name}\"");
    let h = [
        (header::CONTENT_TYPE, "application/octet-stream".to_string()),
        (header::CONTENT_DISPOSITION, disp),
        (header::CONTENT_LENGTH, len.to_string()),
        (header::CACHE_CONTROL, "no-store".into()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
    ];
    (h, crate::stream::body(file, permit)).into_response()
}

async fn tokio_blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ()> {
    tokio::task::spawn_blocking(f).await.map_err(|_| ())
}

/// The public router.
pub fn router(r: Releases) -> Router {
    Router::new()
        .route("/", get(landing))
        .route("/unlock", post(unlock))
        .route("/dl/{grant}/{sha}", get(download))
        .route(
            "/install",
            get(|| async { html(StatusCode::OK, page::install()) }),
        )
        .with_state(r)
}
