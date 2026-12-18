//! DS-109 part 2 (BK-13): the public routes carry the venue zone. `POST /request` reads
//! typed times in the posted `zone` (or that date's tour stop) and stores the venue tz;
//! an unoffered zone is refused; `GET /availability` names the zones and tour stops.

use crate::web_rig;

use serde_json::{json, Value};
use web_rig::{web, Web};

const TOUR: &str = r#"{"tz":"America/New_York","requests":{"enabled":true,
  "lead_hours":48,"horizon_months":12,"per_day":3,"days":"tue,wed,thu,fri,sat,sun",
  "zones":"America/Chicago","tour":"2026-12-08..2026-12-12=America/Denver"}}"#;

fn typed(email: &str, date: &str, zone: Option<&str>) -> Value {
    let mut b = json!({"email": email, "name": "Ada Nocturne", "date": date,
        "start": "20:00", "end": "23:00", "venue": "Nocturne Hall"});
    if let Some(z) = zone {
        b["zone"] = json!(z);
    }
    b
}

async fn post(w: &Web, b: Value) -> (u16, Value) {
    w.call("POST", "/request", None, false, Some(b)).await
}

fn stored(w: &Web, email: &str) -> String {
    let rows = w.lib.intake.list_requests(None, 10).unwrap();
    let q = rows.iter().find(|q| q.email == email).expect("stored");
    format!("{} {}", q.tz, q.day)
}

#[tokio::test]
async fn typed_times_follow_the_tour_stop_or_the_posted_zone() {
    let w = web();
    w.lib.save(TOUR);
    let (c, v) = post(&w, typed("a@nocturne.example", "2026-12-10", None)).await;
    assert_eq!(c, 202, "{v}");
    assert_eq!(
        stored(&w, "a@nocturne.example"),
        "America/Denver 2026-12-10"
    );
    let (c, v) = post(
        &w,
        typed("b@nocturne.example", "2026-12-17", Some("America/Chicago")),
    )
    .await;
    assert_eq!(c, 202, "{v}");
    assert_eq!(
        stored(&w, "b@nocturne.example"),
        "America/Chicago 2026-12-17"
    );
    let (c, v) = post(&w, typed("c@nocturne.example", "2026-12-17", None)).await;
    assert_eq!(c, 202, "{v}");
    assert_eq!(
        stored(&w, "c@nocturne.example"),
        "America/New_York 2026-12-17"
    );
}

#[tokio::test]
async fn an_unoffered_zone_is_refused() {
    let w = web();
    w.lib.save(TOUR);
    for z in ["Europe/Paris", "Mars/Olympus"] {
        let (c, v) = post(&w, typed("d@nocturne.example", "2026-12-17", Some(z))).await;
        assert_eq!(
            (c, v["error"].as_str()),
            (422, Some("intake.invalid")),
            "{z}: {v}"
        );
    }
    assert!(w.lib.intake.list_requests(None, 10).unwrap().is_empty());
}

#[tokio::test]
async fn availability_names_the_zones_and_the_tour() {
    let w = web();
    w.lib.save(TOUR);
    let url = "/availability?from=2026-12-08&days=3";
    let (c, v) = w.call("GET", url, None, false, None).await;
    assert_eq!(c, 200, "{v}");
    assert_eq!(v["tz"], "America/New_York");
    assert_eq!(v["zones"], json!(["America/New_York", "America/Chicago"]));
    let stop = json!([{"from": "2026-12-08", "to": "2026-12-12", "zone": "America/Denver"}]);
    assert_eq!(v["tour"], stop);
    assert_eq!(v["days"].as_array().map(Vec::len), Some(3));
}
