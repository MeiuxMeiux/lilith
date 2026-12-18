//! Drafts, non-public rows and the private kind never reach a public route; private
//! notes never leave the admin routes; admin routes check the live permission.

use crate::common;

use common::{gig, rig, send, NOW};
use lilith_plugin_events::{Kind, Status};

#[tokio::test]
async fn drafts_hidden_rows_and_private_kind_never_go_public() {
    let r = rig("events_drafts");
    let mut draft = gig("Nocturne Draft", NOW + 86_400_000, "UTC");
    draft.status = Status::Draft;
    let mut hidden = gig("Nocturne Hidden", NOW + 86_400_000, "UTC");
    hidden.public = false;
    let mut party = gig("Nocturne Party", NOW + 86_400_000, "UTC");
    party.kind = Kind::Private;
    let ids: Vec<String> = [draft, hidden, party]
        .iter()
        .map(|i| r.svc.create("ed", i).unwrap())
        .collect();
    let (_, list) = send(&r.svc, "GET", "/list.json", None, None).await;
    let (_, feed) = send(&r.svc, "GET", "/feed.ics", None, None).await;
    for id in &ids {
        assert!(!list.contains(id.as_str()) && !feed.contains(id.as_str()));
        let (code, _) = send(&r.svc, "GET", &format!("/{id}.ics"), None, None).await;
        assert_eq!(code, 404);
    }
    for t in ["Nocturne Draft", "Nocturne Hidden", "Nocturne Party"] {
        assert!(!list.contains(t) && !feed.contains(t), "{t}");
    }
}

#[tokio::test]
async fn private_notes_stay_on_admin_routes() {
    let r = rig("events_notes");
    let id = r
        .svc
        .create("ed", &gig("Nocturne Live", NOW + 86_400_000, "UTC"))
        .unwrap();
    for path in [
        "/list.json".to_string(),
        "/feed.ics".into(),
        format!("/{id}.ics"),
    ] {
        let (code, body) = send(&r.svc, "GET", &path, None, None).await;
        assert_eq!(code, 200, "{path}");
        assert!(body.contains("Nocturne Live"), "{path}");
        assert!(
            !body.contains("load-in") && !body.contains("notes_private"),
            "{path}"
        );
    }
    let (code, body) = send(
        &r.svc,
        "GET",
        &format!("/admin/events/{id}"),
        Some("ed"),
        None,
    )
    .await;
    assert_eq!(code, 200);
    assert!(body.contains("load-in via the alley"));
}

#[tokio::test]
async fn admin_routes_check_the_permission_live() {
    let r = rig("events_perms");
    assert_eq!(
        send(&r.svc, "GET", "/admin/events", None, None).await.0,
        401
    );
    assert_eq!(
        send(&r.svc, "GET", "/admin/events", Some("nobody"), None)
            .await
            .0,
        403
    );
    let body = serde_json::to_string(&serde_json::json!({
        "title": "Nocturne Radio", "kind": "radio", "starts_at": NOW, "tz": "Europe/Berlin"
    }))
    .unwrap();
    let (code, made) = send(&r.svc, "POST", "/admin/events", Some("ed"), Some(body)).await;
    assert_eq!(code, 200, "{made}");
    let venue = r#"{"name":"Nocturne Hall","city":"Nocturne City"}"#.to_string();
    let (code, _) = send(
        &r.svc,
        "POST",
        "/admin/venues",
        Some("ed"),
        Some(venue.clone()),
    )
    .await;
    assert_eq!(code, 403, "venues need events.manage");
    let (code, _) = send(&r.svc, "POST", "/admin/venues", Some("boss"), Some(venue)).await;
    assert_eq!(code, 200);
    let acts = r.actions.lock().unwrap().clone();
    assert_eq!(acts, ["events.create", "events.venue.create"]);
    // A new event defaults to a draft: nothing public yet.
    let (_, list) = send(&r.svc, "GET", "/list.json", None, None).await;
    assert!(!list.contains("Nocturne Radio"));
}

#[tokio::test]
async fn bad_input_is_refused() {
    let r = rig("events_bad");
    let mut i = gig("Nocturne", NOW, "Not/AZone");
    assert!(r.svc.create("ed", &i).is_err());
    i.tz = "UTC".into();
    i.ticket_url = "javascript:alert(1)".into();
    assert!(r.svc.create("ed", &i).is_err());
    i.ticket_url = String::new();
    i.ends_at = Some(NOW - 1);
    assert!(r.svc.create("ed", &i).is_err());
    i.ends_at = None;
    i.venue_id = Some("nope".into());
    assert!(r.svc.create("ed", &i).is_err());
}
