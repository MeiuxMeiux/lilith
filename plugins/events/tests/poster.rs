//! DS-48 posters: the slots an event maps to (venue only once announced, never the
//! private notes) and the admin route (live `events.edit`, sizes listed, host renders).

use crate::common;

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, Request};
use common::{gig, rig, HOUR, NOW};
use http_body_util::BodyExt;
use lilith_plugin_events::poster::content;
use lilith_plugin_events::venue::Venue;
use lilith_plugin_events::{routes, Host, Site, Status};
use tower::ServiceExt;

fn site() -> Site {
    Site {
        host: "nocturne.example".into(),
        name: "Nocturne".into(),
    }
}

/// The fake host, plus a renderer that echoes the slots back as `k=v` lines.
struct Echoing(Arc<dyn Host>);
impl Host for Echoing {
    fn who(&self, h: &HeaderMap) -> Option<String> {
        self.0.who(h)
    }
    fn can(&self, m: &str, p: &str) -> bool {
        self.0.can(m, p)
    }
    fn poster(&self, c: &BTreeMap<String, String>, size: &str) -> Option<Vec<u8>> {
        let mut out = format!("size={size}\n");
        c.iter()
            .for_each(|(k, v)| out.push_str(&format!("{k}={v}\n")));
        Some(out.into_bytes())
    }
}

/// The default `Host::poster` (no renderer).
struct NoRenderer(Arc<dyn Host>);
impl Host for NoRenderer {
    fn who(&self, h: &HeaderMap) -> Option<String> {
        self.0.who(h)
    }
    fn can(&self, m: &str, p: &str) -> bool {
        self.0.can(m, p)
    }
}

#[test]
fn slots_follow_the_event() {
    let r = rig("poster_slots");
    let v = Venue {
        id: String::new(),
        name: "The Vault".into(),
        city: "Nocturne City".into(),
        address: String::new(),
        url: String::new(),
    };
    let vid = r.svc.add_venue("boss", &v).unwrap();
    let mut input = gig("Nocturne Late Session", NOW + 24 * HOUR, "Europe/Berlin");
    input.venue_id = Some(vid.clone());
    input.ends_at = Some(NOW + 27 * HOUR);
    let id = r.svc.create("ed", &input).unwrap();
    let e = r.svc.get(&id).unwrap().unwrap();
    let v = Venue { id: vid, ..v };
    let c = content(&e, Some(&v), &site());
    assert_eq!(c["kicker"], "LIVE");
    assert_eq!(c["headline"], "Nocturne Late Session");
    assert_eq!(c["date"], "Sat 16 Jan 2027");
    assert_eq!(c["time"], "13:00 - 16:00", "wall time in the event's zone");
    assert_eq!(
        (c["venue"].as_str(), c["city"].as_str()),
        ("The Vault", "Nocturne City")
    );
    assert_eq!(c["info"], "tickets.example/nocturne");
    assert_eq!(c["qr"], "https://tickets.example/nocturne");
    assert!(
        !c.values().any(|x| x.contains("alley")),
        "private notes never on a poster"
    );

    let mut draft = e.clone();
    draft.status = Status::Draft;
    let c = content(&draft, Some(&v), &site());
    assert_eq!(
        (c["venue"].as_str(), c["city"].as_str()),
        ("", ""),
        "unconfirmed: no venue"
    );
    draft.status = Status::Cancelled;
    draft.ticket_url.clear();
    let c = content(&draft, None, &site());
    assert_eq!(
        (c["kicker"].as_str(), c["info"].as_str()),
        ("CANCELLED", "nocturne.example/events")
    );
}

async fn get(
    host: Arc<dyn Host>,
    svc: &lilith_plugin_events::Events,
    path: &str,
    who: &str,
) -> (u16, String) {
    let app = routes::router(svc.clone(), host, site());
    let req = Request::get(path)
        .header("x-who", who)
        .body(Body::empty())
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    let code = res.status().as_u16();
    let b = res.into_body().collect().await.unwrap().to_bytes();
    (code, String::from_utf8_lossy(&b).into_owned())
}

#[tokio::test]
async fn route_checks_perm_size_and_renderer() {
    let r = rig("poster_route");
    let id = r
        .svc
        .create("ed", &gig("Nocturne", NOW + HOUR, "UTC"))
        .unwrap();
    let h: Arc<dyn Host> = Arc::new(Echoing(common::host()));
    let p = format!("/admin/events/{id}/poster/story.png");
    let (code, body) = get(h.clone(), &r.svc, &p, "ed").await;
    assert_eq!(code, 200);
    assert!(body.starts_with("size=story\n") && body.contains("headline=Nocturne\n"));
    assert_eq!(get(h.clone(), &r.svc, &p, "nobody").await.0, 403);
    let bad = format!("/admin/events/{id}/poster/huge.png");
    assert_eq!(get(h.clone(), &r.svc, &bad, "ed").await.0, 404);
    assert_eq!(
        get(h, &r.svc, "/admin/events/nope/poster/feed.png", "ed")
            .await
            .0,
        404
    );
    let none: Arc<dyn Host> = Arc::new(NoRenderer(common::host()));
    assert_eq!(get(none, &r.svc, &p, "ed").await.0, 404, "no renderer: 404");
}
