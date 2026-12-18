//! schema.org `MusicEvent` JSON-LD for one public event (the host puts it in a
//! `<script type="application/ld+json">` through the skin's escaping).

use serde_json::{json, Value};

use crate::model::Kind;
use crate::public::Public;

/// The event's start/end as RFC 3339 UTC.
fn iso(ms: i64) -> Option<String> {
    jiff::Timestamp::from_millisecond(ms)
        .ok()
        .map(|t| t.to_string())
}

/// One `MusicEvent`; `performer` is the site's artist name.
pub fn music_event(p: &Public, performer: &str) -> Value {
    let status = if p.cancelled {
        "https://schema.org/EventCancelled"
    } else {
        "https://schema.org/EventScheduled"
    };
    let online = p.kind == Kind::Radio;
    let mut v = json!({
        "@context": "https://schema.org",
        "@type": "MusicEvent",
        "name": p.title,
        "startDate": iso(p.starts_at),
        "eventStatus": status,
        "eventAttendanceMode": if online {
            "https://schema.org/OnlineEventAttendanceMode"
        } else {
            "https://schema.org/OfflineEventAttendanceMode"
        },
        "performer": { "@type": "Person", "name": performer },
    });
    if let Some(end) = p.ends_at.and_then(iso) {
        v["endDate"] = json!(end);
    }
    let venue = p.venue.as_ref();
    if !online && (venue.is_some() || !p.city.is_empty()) {
        v["location"] = json!({
            "@type": "Place",
            "name": venue.map_or(p.city.as_str(), |x| x.name.as_str()),
            "address": venue.map_or(p.city.as_str(), |x| x.address.as_str()),
        });
    }
    if !p.ticket_url.is_empty() {
        v["offers"] = json!({ "@type": "Offer", "url": p.ticket_url });
    }
    v
}
