//! DS-109 venue zone per request: `requests.zones` (offered IANA names) and
//! `requests.tour` (`from..to=Zone` stops) give each request its own zone; the span is
//! read in it, weekday and blackout follow the venue-local date, and the stored `tz` is
//! the venue's. An unknown or unoffered zone is refused.

mod request_rig;

use jiff::civil::date;
use lilith_anansi::Verdict;
use lilith_plugin_intake::request::{req_rules_from, NewRequest};
use lilith_plugin_intake::IntakeError as E;
use request_rig::{details, rig, Rig};

const TOUR: &str = r#"{"tz":"America/New_York","requests":{"enabled":true,
  "lead_hours":48,"horizon_months":12,"per_day":1,"days":"tue,wed,thu,fri,sat,sun",
  "zones":"America/Chicago, America/Denver, Mars/Olympus, America/Chicago",
  "tour":"2026-12-08..2026-12-12=America/Denver, nonsense, 2026-12-20=Bad/Zone"}}"#;

fn toured() -> Rig {
    let r = rig();
    r.save(TOUR);
    r
}

fn utc(y: i16, m: i8, d: i8, h: i8, min: i8) -> i64 {
    let at = date(y, m, d)
        .at(h, min, 0, 0)
        .to_zoned(jiff::tz::TimeZone::UTC);
    at.unwrap().timestamp().as_millisecond()
}

fn send(r: &Rig, zone: &str, (a, b): (i64, i64)) -> Result<String, E> {
    let n = NewRequest {
        email: "ada@nocturne.example",
        name: "Ada Nocturne",
        start_ms: a,
        end_ms: b,
        details: details(),
        source: "site:book",
    };
    let id = r
        .intake
        .submit_request_at(&n, zone, Verdict::Ham)?
        .to_string();
    r.intake
        .get_request(&id)
        .map(|q| format!("{} {}", q.tz, q.day))
}

#[test]
fn rules_parse_zones_and_tour() {
    let r = req_rules_from(Some(TOUR));
    assert_eq!(
        r.zones,
        ["America/Chicago", "America/Denver"],
        "unknown + repeat dropped"
    );
    assert_eq!(r.tour.len(), 1, "bad stops dropped");
    assert_eq!(r.zone_on(date(2026, 12, 10)), "America/Denver");
    assert_eq!(r.zone_on(date(2026, 12, 12)), "America/Denver", "inclusive");
    assert_eq!(
        r.zone_on(date(2026, 12, 13)),
        "America/New_York",
        "owner tz after"
    );
    assert!(req_rules_from(None).zones.is_empty());
}

#[test]
fn typed_span_reads_the_venue_zone() {
    let r = req_rules_from(Some(TOUR));
    let (z, a, b) = r.typed_span("", "2026-12-10", "20:00", "23:00").unwrap();
    assert_eq!(z, "America/Denver", "tour stop is the default");
    assert_eq!((a, b), (utc(2026, 12, 11, 3, 0), utc(2026, 12, 11, 6, 0)));
    let (z, a, _) = r
        .typed_span("America/Chicago", "2026-12-10", "20:00", "23:00")
        .unwrap();
    assert_eq!(
        (z.as_str(), a),
        ("America/Chicago", utc(2026, 12, 11, 2, 0))
    );
    let (z, a, _) = r.typed_span("", "2026-12-15", "20:00", "21:00").unwrap();
    assert_eq!(
        (z.as_str(), a),
        ("America/New_York", utc(2026, 12, 16, 1, 0))
    );
    for bad in ["Europe/Paris", "Mars/Olympus", "../etc"] {
        let e = r.typed_span(bad, "2026-12-10", "20:00", "23:00");
        assert!(matches!(e, Err(E::Invalid(_))), "{bad}: {e:?}");
    }
}

#[test]
fn request_stores_the_venue_zone_and_day() {
    let r = toured();
    // Sunday 22:30 in Denver is Monday 00:30 in New York (Mondays are off).
    let span = (utc(2026, 12, 14, 5, 30), utc(2026, 12, 14, 6, 30));
    let e = send(&r, "America/New_York", span);
    assert!(
        matches!(e, Err(E::OutsideHours)),
        "owner zone: Monday {e:?}"
    );
    let ok = send(&r, "America/Denver", span).unwrap();
    assert_eq!(ok, "America/Denver 2026-12-13", "venue-local Sunday");
    // No zone: the tour stop for the date, else the owner zone.
    let stop = (utc(2026, 12, 10, 3, 0), utc(2026, 12, 10, 6, 0));
    assert_eq!(send(&r, "", stop).unwrap(), "America/Denver 2026-12-09");
}

#[test]
fn unknown_or_unoffered_zone_is_refused() {
    let r = toured();
    let span = (utc(2026, 12, 17, 1, 0), utc(2026, 12, 17, 3, 0));
    for bad in ["Europe/Paris", "Mars/Olympus", "UTC"] {
        assert!(matches!(send(&r, bad, span), Err(E::Invalid(_))), "{bad}");
    }
    assert!(r.intake.list_requests(None, 10).unwrap().is_empty());
}

#[test]
fn venue_json_lists_zones_and_tour() {
    let v = req_rules_from(Some(TOUR)).venue_json();
    let zones = ["America/New_York", "America/Chicago", "America/Denver"];
    assert_eq!(v["zones"], serde_json::json!(zones), "owner first");
    let stop =
        serde_json::json!([{"from": "2026-12-08", "to": "2026-12-12", "zone": "America/Denver"}]);
    assert_eq!(v["tour"], stop);
}
