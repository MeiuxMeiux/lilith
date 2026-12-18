//! W1-32: `POST /admin/api/fonts` (multipart: family, licence, licence_text, kind, file),
//! settings.edit + CSRF + step-up; parse/check/store run under `crate::heavy` (503 busy).
//! Typed by bytes: woff2 stored; TTF/OTF 415 `convert_unavailable`; else 415 `not_a_font`.
//! Write-once `<data>/fonts/<slug>.<sha256/16>.woff2` (same bytes: no-op) after `fonts_check`;
//! `fonts_db` keeps row, licence, quota (507), audit; U8: slug taken = 409 `font_family_taken`.

#[path = "fonts_check.rs"]
pub mod check;
#[path = "fonts_db.rs"]
pub mod db;
#[path = "fonts_serve.rs"]
mod serve;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use lilith_auth::session::http::{CsrfGuard, Refusal, RequireSession};
use serde_json::json;

use crate::multipart::{boundary, parse};
use crate::perms::role_with;
use crate::state::{err, internal, json, AppState};

/// The client's cap (ui/admin/fonts/src/sniff.js MAX_FONT).
pub const MAX_FONT: usize = 8 * 1024 * 1024;
const MAX_LICENCE: usize = 64 * 1024;
const LICENCES: &[&str] = &["OFL-1.1", "other"];

/// The route's body limit: one font, its licence note and the form overhead.
pub const BODY_LIMIT: usize = MAX_FONT + MAX_LICENCE + 4096;

pub fn routes() -> Router<AppState> {
    let limit = DefaultBodyLimit::max(BODY_LIMIT);
    Router::new()
        .route("/admin/api/fonts", post(upload).layer(limit))
        .route("/fonts/{file}", get(serve::serve))
}

fn family_ok(f: &str) -> bool {
    let b = f.as_bytes();
    (1..=64).contains(&b.len())
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == b' ' || *c == b'-')
}

/// woff2 magic plus its header's total-length field matching the file size.
fn kind(b: &[u8]) -> &'static str {
    match b.get(..4) {
        Some(b"wOF2") if b.len() >= 48 && b[8..12] == (b.len() as u32).to_be_bytes() => "woff2",
        Some(b"wOF2") => "",
        Some([0, 1, 0, 0] | b"true" | b"OTTO") => "convert",
        _ => "",
    }
}

async fn upload(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(r) = role_with(&st, s.user, "settings.edit") {
        return *r;
    }
    if !s.stepped_up() {
        return Refusal::StepUp.into_response();
    }
    let by = s.user.to_string();
    crate::heavy::respond(st.heavy.clone(), move || accept(&st, &h, &body, &by)).await
}

/// Parse, check and store: the heavy part, on the blocking pool (SEC1-HEAVY-BLOCKING).
fn accept(st: &AppState, h: &HeaderMap, body: &[u8], by: &str) -> Response {
    let ct = h
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let Some(form) = boundary(ct).and_then(|b| parse(body, &b)) else {
        return err(StatusCode::BAD_REQUEST, "bad_form");
    };
    let text = |k: &str| {
        form.get(k)
            .and_then(|p| std::str::from_utf8(&p.data).ok())
            .map(str::trim)
    };
    let (Some(family), Some(licence), Some(note)) =
        (text("family"), text("licence"), text("licence_text"))
    else {
        return err(StatusCode::BAD_REQUEST, "bad_form");
    };
    if !family_ok(family) {
        return err(StatusCode::BAD_REQUEST, "bad_family");
    }
    if !LICENCES.contains(&licence) || note.is_empty() || note.len() > MAX_LICENCE {
        return err(StatusCode::BAD_REQUEST, "licence_required");
    }
    let Some(file) = form.get("file").filter(|f| !f.data.is_empty()) else {
        return err(StatusCode::BAD_REQUEST, "bad_form");
    };
    if file.data.len() > MAX_FONT {
        return err(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    }
    match kind(&file.data) {
        "woff2" => {
            if let Err(bad) = check::check(&file.data) {
                let code = match bad {
                    check::TOO_BIG => StatusCode::PAYLOAD_TOO_LARGE,
                    _ => StatusCode::UNSUPPORTED_MEDIA_TYPE,
                };
                return err(code, bad);
            }
        }
        "convert" => return err(StatusCode::UNSUPPORTED_MEDIA_TYPE, "convert_unavailable"),
        _ => return err(StatusCode::UNSUPPORTED_MEDIA_TYPE, "not_a_font"),
    }
    let hex = db::hex(&file.data);
    let slug = family.to_ascii_lowercase().replace(' ', "-");
    let name = format!("{slug}.{}.woff2", &hex[..16]);
    let up = db::Upload {
        name: &name,
        sha: &hex,
        family,
        licence,
        note,
        bytes: &file.data,
        by,
    };
    match db::store(st, &up) {
        Ok(Ok(db::Stored::Ok)) => {}
        Ok(Ok(db::Stored::Taken { family: have })) => {
            let body = json!({ "error": "font_family_taken", "family": have });
            return json(StatusCode::CONFLICT, body);
        }
        Ok(Ok(db::Stored::Quota { used })) => {
            let body = json!({ "error": "font_quota", "used": used, "quota": db::QUOTA });
            return json(StatusCode::INSUFFICIENT_STORAGE, body);
        }
        Ok(Err(e)) => return internal(e),
        Err(e) => return internal(e),
    }
    json(
        StatusCode::OK,
        json!({ "family": family, "kind": "woff2", "licence": licence, "file": format!("/fonts/{name}"), "sha256": hex, "size": file.data.len() }),
    )
}
