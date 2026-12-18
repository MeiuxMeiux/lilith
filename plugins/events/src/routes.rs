//! Public routes under `/p/events`: the list JSON (with JSON-LD), the ICS feed and one
//! ICS per event. Admin routes live in [`crate::admin`]. [`TABLE`] lists every route
//! with the permission it needs (`None` = public); a test holds it to the router.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::json;

use crate::admin::{self, EDIT, MANAGE};
use crate::{ics, jsonld, public, Events, Host};

/// Who the site is: its host (ICS UIDs) and the artist name (calendar and JSON-LD).
#[derive(Debug, Clone)]
pub struct Site {
    pub host: String,
    pub name: String,
}

/// Router state: the service, the caller port and the site identity.
pub type St = (Events, Arc<dyn Host>, Site);

/// Every route this plugin mounts: (method, path under `/p/events`, permission).
pub const TABLE: &[(&str, &str, Option<&str>)] = &[
    ("GET", "/ping", None),
    ("GET", "/list.json", None),
    ("GET", "/feed.ics", None),
    ("GET", "/{file}", None),
    ("GET", "/admin/events", Some(EDIT)),
    ("POST", "/admin/events", Some(EDIT)),
    ("GET", "/admin/events/{id}", Some(EDIT)),
    ("POST", "/admin/events/{id}", Some(EDIT)),
    ("GET", "/admin/events/{id}/poster/{file}", Some(EDIT)),
    ("GET", "/admin/venues", Some(EDIT)),
    ("POST", "/admin/venues", Some(MANAGE)),
    ("POST", "/admin/venues/{id}", Some(MANAGE)),
];

const ICS: &str = "text/calendar; charset=utf-8";
const CACHE: (header::HeaderName, &str) = (header::CACHE_CONTROL, "public, max-age=300");

/// The wired routes (the plugin adds `/ping`).
pub fn router(svc: Events, host: Arc<dyn Host>, site: Site) -> Router {
    Router::new()
        .route("/list.json", get(list))
        .route("/feed.ics", get(feed))
        .route("/{file}", get(one))
        .route("/admin/events/{id}/poster/{file}", get(crate::poster::png))
        .merge(admin::router())
        .with_state((svc, host, site))
}

async fn list(State((svc, _, site)): State<St>) -> Response {
    let Ok(all) = svc.public() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let (up, past) = public::split(all, svc.now());
    let ld: Vec<_> = up
        .iter()
        .map(|p| jsonld::music_event(p, &site.name))
        .collect();
    let body = json!({ "upcoming": up, "past": past, "jsonld": ld });
    ([CACHE], axum::Json(body)).into_response()
}

async fn feed(State((svc, _, site)): State<St>) -> Response {
    match svc.public() {
        Ok(all) => {
            let body = ics::calendar(&all, &site.host, &site.name);
            ([(header::CONTENT_TYPE, ICS), CACHE], body).into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `/{id}.ics`: one public event; anything else (drafts included) is a 404.
async fn one(State((svc, _, site)): State<St>, Path(file): Path<String>) -> Response {
    let Some(id) = file.strip_suffix(".ics") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(all) = svc.public() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    match all.into_iter().find(|p| p.id == id) {
        Some(p) => {
            let body = ics::calendar(&[p], &site.host, &site.name);
            ([(header::CONTENT_TYPE, ICS), CACHE], body).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
