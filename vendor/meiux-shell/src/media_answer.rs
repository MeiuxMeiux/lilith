// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! One scheme request forwarded to Core's `/v1/media/*` route with the bearer,
//! and Core's answer copied back (child of `media`; the URL shapes live there).

use std::sync::OnceLock;

use tauri::http::header::{HeaderValue, CONTENT_LENGTH, RANGE};
use tauri::http::{Method, Request, Response, StatusCode};

use crate::core_start::CoreInfo;

/// Statuses a media route answers itself; anything else (the guard's 401/403
/// envelopes, a 5xx) becomes the empty 404.
const MEDIA_STATUSES: [u16; 5] = [200, 206, 404, 405, 416];

/// Headers copied from Core's answer; hop-by-hop ones are not.
const COPIED: [&str; 8] = [
    "content-type",
    "content-length",
    "content-range",
    "accept-ranges",
    "cache-control",
    "referrer-policy",
    "x-content-type-options",
    "last-modified",
];

/// The page (tauri://localhost, http://tauri.localhost) is another origin
/// than every media URL, so `fetch` needs the CORS headers; `<audio>` without
/// `crossorigin` does not. No credentials ride on these requests.
fn cors(builder: tauri::http::response::Builder) -> tauri::http::response::Builder {
    builder
        .header("access-control-allow-origin", "*")
        .header("access-control-allow-headers", "range")
        .header("access-control-allow-methods", "GET, HEAD")
        .header(
            "access-control-expose-headers",
            "content-range, content-length, accept-ranges, content-type",
        )
}

fn not_found() -> Response<Vec<u8>> {
    cors(Response::builder())
        .status(StatusCode::NOT_FOUND)
        .header(CONTENT_LENGTH, "0")
        .body(Vec::new())
        .unwrap_or_default()
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .no_proxy() // loopback only; a system proxy must never see the bearer
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_default()
    })
}

/// Answer one scheme request through Core at `path` (the app's route for its URL; None = 404).
pub async fn answer(
    scheme: &str,
    path: Option<String>,
    info: Option<CoreInfo>,
    request: Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    let (Some(base), Some(token)) = info.map(|i| (i.url, i.token)).unwrap_or_default() else {
        return not_found();
    };
    let Some(path) = path else {
        return not_found();
    };
    let method = match *request.method() {
        Method::OPTIONS => {
            let mut preflight = not_found();
            *preflight.status_mut() = StatusCode::NO_CONTENT;
            return preflight;
        }
        Method::GET => reqwest::Method::GET,
        Method::HEAD => reqwest::Method::HEAD,
        _ => {
            let mut refused = not_found();
            *refused.status_mut() = StatusCode::METHOD_NOT_ALLOWED;
            return refused;
        }
    };
    let mut outgoing = client().request(method, format!("{base}{path}")).bearer_auth(token);
    if let Some(range) = request.headers().get(RANGE).and_then(|v| v.to_str().ok()) {
        outgoing = outgoing.header(reqwest::header::RANGE, range);
    }
    let reply = match outgoing.send().await {
        Ok(reply) if MEDIA_STATUSES.contains(&reply.status().as_u16()) => reply,
        Ok(reply) => {
            tracing::warn!(
                scheme,
                status = reply.status().as_u16(),
                "core refused a media request"
            );
            return not_found();
        }
        Err(error) => {
            tracing::warn!(scheme, error = %error, "core media request failed");
            return not_found();
        }
    };
    let mut response = cors(Response::builder()).status(reply.status().as_u16());
    for name in COPIED {
        if let Some(value) =
            reply.headers().get(name).and_then(|v| HeaderValue::from_bytes(v.as_bytes()).ok())
        {
            response = response.header(name, value);
        }
    }
    let body = match reply.bytes().await {
        Ok(bytes) => bytes.to_vec(),
        Err(error) => {
            tracing::warn!(scheme, error = %error, "core media body failed");
            return not_found();
        }
    };
    response.body(body).unwrap_or_else(|_| not_found())
}
