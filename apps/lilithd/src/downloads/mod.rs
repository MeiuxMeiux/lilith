//! W6-02b Hermes downloads, served by lilithd. Public: `GET /downloads` (the page; skin
//! worn like the Listen page), `/downloads/style.css`, and the channel's signed
//! `manifest.json` + `manifest.json.sig` from `<data>/downloads/<channel>/`, which clients
//! verify themselves (lilith-update). Everything but the page shell is 404 while the
//! rollout switch is off (the default). Admin API in [`admin`]. BETA-REL-01a: a channel
//! with a release published in the database ([`releases`]) serves those exact bytes;
//! with none, the files under `<data>/downloads/<channel>/` as before. The page renders
//! only a manifest whose signature verifies ([`check::shown`]); else "no release".

mod admin;
pub mod check;
mod page;
mod plain;
pub mod releases;
pub mod switch;

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use lilith_auth::session::Session;

use crate::state::AppState;

pub const PAGE: &str = "/downloads";
/// The channel the page shows.
pub const CHANNEL: &str = "stable";
/// The only channel names served (anything else is 404, never a path).
pub const CHANNELS: &[&str] = &["stable", "beta"];
/// RBAC permission for reading and flipping the switch.
pub const PERM: &str = "settings.edit";
const MAX: u64 = 256 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(PAGE, get(show))
        .route("/downloads/style.css", get(plain::css))
        .route("/downloads/release-keys.pub", get(plain::keys))
        .route("/downloads/{channel}/{file}", get(file))
        .route("/admin/api/downloads", get(admin::read).put(admin::flip))
        .route(
            "/admin/api/downloads/releases/{channel}",
            get(admin::history).post(admin::publish),
        )
        .route(
            "/admin/api/downloads/releases/{channel}/rollback",
            post(admin::rollback),
        )
}

fn on(st: &AppState) -> bool {
    st.store.read(switch::is_on).unwrap_or(false)
}

/// The served bytes of `<channel>/<file>`, for an allowlisted channel and the two
/// published file names only (so no `..`, no absolute path): the database release when
/// one exists and release keys are configured (the sig with one trailing newline, as
/// signing tools write it), else
/// `<data>/downloads/<channel>/<file>` capped at [`MAX`].
fn raw(st: &AppState, channel: &str, file: &str) -> Option<Vec<u8>> {
    let plain = CHANNELS.contains(&channel);
    let known = file == "manifest.json" || file == "manifest.json.sig";
    if !(plain && known) {
        return None;
    }
    let db = || {
        st.store
            .read(|c| releases::current(c, channel))
            .ok()
            .flatten()
    };
    if let Some(r) = (!check::keys(&st.data).is_empty()).then(db).flatten() {
        return Some(match file {
            "manifest.json" => r.manifest.into_bytes(),
            _ => format!("{}\n", r.sig).into_bytes(),
        });
    }
    let path = st.data.join("downloads").join(channel).join(file);
    let ok = std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX);
    ok.then(|| std::fs::read(path).ok()).flatten()
}

async fn show(State(st): State<AppState>, s: Option<Extension<Session>>, h: HeaderMap) -> Response {
    let on = on(&st);
    let pair = || {
        Some((
            raw(&st, CHANNEL, "manifest.json")?,
            raw(&st, CHANNEL, "manifest.json.sig")?,
        ))
    };
    let m = on
        .then(pair)
        .flatten()
        .and_then(|(b, s)| check::shown(&st.data, CHANNEL, &b, &s));
    let prev = m.as_ref().and_then(|_| {
        let r = st.store.read(|c| releases::previous(c, CHANNEL)).ok()??;
        check::kept(&st.data, CHANNEL, r.manifest.as_bytes(), r.sig.as_bytes())
    });
    let cookie = h.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let user = s.map(|Extension(s)| s.user);
    let worn = crate::ui::Looks::new(st.store.clone())
        .ok()
        .map(|l| l.wear(user, cookie));
    let mut head = worn.as_ref().map(|w| w.links.clone()).unwrap_or_default();
    head += "<link rel=\"stylesheet\" href=\"/downloads/style.css\">";
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Downloads</title>{head}</head><body>{}</body></html>",
        page::body(on, CHANNEL, m.as_ref(), prev.as_ref())
    );
    let hd = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (hd, html).into_response()
}

async fn file(
    State(st): State<AppState>,
    Path((channel, file)): Path<(String, String)>,
) -> Response {
    let found = on(&st).then(|| raw(&st, &channel, &file)).flatten();
    let Some(bytes) = found else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let kind = if file.ends_with(".sig") {
        "text/plain; charset=utf-8"
    } else {
        "application/json"
    };
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        bytes,
    )
        .into_response()
}
