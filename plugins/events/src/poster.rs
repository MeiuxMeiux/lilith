//! Posters (DS-48): [`content`] maps one event to poster slots, and
//! `GET /p/events/admin/events/{id}/poster/{size}.png` (`events.edit`, read live) asks
//! the host to render them ([`crate::Host::poster`]; `None` = 404, e.g. no renderer).
//! Venue and city show only once the event is announced (a confirmed date); private
//! notes never reach a slot. The host caches by content hash, so an edit re-renders.

use std::collections::BTreeMap;

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use jiff::tz::TimeZone;
use jiff::Timestamp;

use crate::admin::EDIT;
use crate::routes::{Site, St};
use crate::venue::Venue;
use crate::{Event, Kind, Status};

/// Poster sizes the route accepts (the host's renderer defines the pixels).
pub const SIZES: [&str; 3] = ["feed", "story", "a4"];

fn kicker(e: &Event) -> &'static str {
    if e.status == Status::Cancelled {
        return "CANCELLED";
    }
    match e.kind {
        Kind::Gig => "LIVE",
        Kind::Radio => "ON AIR",
        Kind::Residency => "RESIDENCY",
        Kind::Private => "PRIVATE EVENT",
    }
}

/// The poster slots for `e` (`venue` is its venue row, if any).
pub fn content(e: &Event, venue: Option<&Venue>, site: &Site) -> BTreeMap<String, String> {
    let tz = TimeZone::get(&e.tz).unwrap_or(TimeZone::UTC);
    let at = Timestamp::from_millisecond(e.starts_at).map(|t| t.to_zoned(tz.clone()));
    let (date, mut time) = match &at {
        Ok(z) => (
            z.strftime("%a %-d %b %Y").to_string(),
            z.strftime("%H:%M").to_string(),
        ),
        Err(_) => (String::new(), String::new()),
    };
    if let Some(end) = e.ends_at.and_then(|m| Timestamp::from_millisecond(m).ok()) {
        time = format!("{time} - {}", end.to_zoned(tz).strftime("%H:%M"));
    }
    let confirmed = e.status == Status::Announced;
    let (place, city) = match (confirmed, venue) {
        (false, _) => (String::new(), String::new()),
        (true, Some(v)) => {
            let city = if e.city.is_empty() {
                v.city.clone()
            } else {
                e.city.clone()
            };
            (v.name.clone(), city)
        }
        (true, None) => (String::new(), e.city.clone()),
    };
    let info = if e.ticket_url.is_empty() {
        format!("{}/events", site.host)
    } else {
        e.ticket_url.clone()
    };
    let qr = if info.starts_with("https://") {
        info.clone()
    } else {
        format!("https://{info}")
    };
    let pairs = [
        ("kicker", kicker(e).to_string()),
        ("headline", e.title.clone()),
        ("date", date),
        ("time", time),
        ("venue", place),
        ("city", city),
        ("info", info.trim_start_matches("https://").to_string()),
        ("qr", qr),
        ("footer", site.name.clone()),
    ];
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

/// `GET /admin/events/{id}/poster/{size}.png`.
pub(crate) async fn png(
    State(st): State<St>,
    head: HeaderMap,
    Path((id, file)): Path<(String, String)>,
) -> Response {
    match st.1.who(&head) {
        Some(who) if st.1.can(&who, EDIT) => {}
        Some(_) => return StatusCode::FORBIDDEN.into_response(),
        None => return StatusCode::UNAUTHORIZED.into_response(),
    }
    let Some(size) = file.strip_suffix(".png").filter(|s| SIZES.contains(s)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(Some(e)) = st.0.get(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let venues = st.0.venues().unwrap_or_default();
    let venue = e
        .venue_id
        .as_ref()
        .and_then(|v| venues.iter().find(|x| &x.id == v));
    match st.1.poster(&content(&e, venue, &st.2), size) {
        Some(bytes) => {
            let cache = (header::CACHE_CONTROL, "private, no-store");
            ([(header::CONTENT_TYPE, "image/png"), cache], bytes).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
