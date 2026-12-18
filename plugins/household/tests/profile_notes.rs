//! Staff profile notes and tags (DD-36): internal-only (parents never see them), pinned
//! first, every view and change in the access log and shown back as `viewers`.

mod common;

use common::files::kid;
use common::rig;
use common::web::call;
use serde_json::json;

const NOTE: &str = "Nocturne-internal: prefers the window seat, ask about the late pickup";

#[tokio::test]
async fn parents_never_see_internal_notes() {
    let r = rig();
    let app = r.app();
    let id = kid(&r);
    let p = format!("/api/admin/profiles/kid/{id}");
    let b = json!({"body": NOTE, "pinned": true}).to_string();
    let (s, n) = call(&app, "POST", &format!("{p}/notes"), "staff", b.as_bytes()).await;
    assert_eq!(s, 200, "{n}");
    assert_eq!(
        (n["author"].as_str(), n["pinned"].as_bool()),
        (Some("staff"), Some(true))
    );

    for (m, uri) in [("GET", p.clone()), ("POST", format!("{p}/notes"))] {
        assert_eq!(
            call(&app, m, &uri, "ada", b.as_bytes()).await.0,
            403,
            "{uri}"
        );
    }
    for uri in ["/api/me", "/api/export"] {
        let (s, v) = call(&app, "GET", uri, "ada", b"").await;
        assert_eq!(s, 200);
        assert!(
            !v.to_string().contains("window seat"),
            "{uri} leaked a note"
        );
    }
    assert_eq!(call(&app, "GET", &p, "ghost", b"").await.0, 403);
    assert_eq!(call(&app, "GET", &p, "", b"").await.0, 401);
    let (s, _) = call(&app, "GET", "/api/admin/profiles/kid/nobody", "staff", b"").await;
    assert_eq!(s, 404);
    let (s, _) = call(&app, "GET", "/api/admin/profiles/pet/x", "staff", b"").await;
    assert_eq!(s, 404);
}

#[tokio::test]
async fn notes_pin_and_list_pinned_first() {
    let r = rig();
    let app = r.app();
    let id = kid(&r);
    let p = "/api/admin/profiles/guardian/ada";
    let mut ids = Vec::new();
    for (i, body) in ["first Nocturne note", "second Nocturne note"]
        .iter()
        .enumerate()
    {
        r.set(common::NOW + i as i64 * 1000);
        let b = json!({ "body": body }).to_string();
        let (s, n) = call(&app, "POST", &format!("{p}/notes"), "staff", b.as_bytes()).await;
        assert_eq!(s, 200, "{n}");
        ids.push(n["id"].as_str().unwrap().to_string());
    }
    let pin = json!({"pinned": true}).to_string();
    let (s, n) = call(
        &app,
        "PUT",
        &format!("{p}/notes/{}", ids[0]),
        "staff",
        pin.as_bytes(),
    )
    .await;
    assert_eq!((s.as_u16(), n["pinned"].as_bool()), (200, Some(true)));
    let (_, v) = call(&app, "GET", p, "staff", b"").await;
    assert_eq!(v["notes"][0]["id"], ids[0].as_str());
    assert_eq!(v["notes"][1]["id"], ids[1].as_str());
    assert_eq!(v["name"], "ada Nocturne");
    // A note id from another profile is unknown here.
    let other = format!("/api/admin/profiles/kid/{id}/notes/{}", ids[0]);
    assert_eq!(
        call(&app, "PUT", &other, "staff", pin.as_bytes()).await.0,
        404
    );
    let empty = json!({"body": "   "}).to_string();
    assert_eq!(
        call(
            &app,
            "POST",
            &format!("{p}/notes"),
            "staff",
            empty.as_bytes()
        )
        .await
        .0,
        422
    );
}

#[tokio::test]
async fn tags_normalize_and_every_view_and_change_is_logged() {
    let r = rig();
    let app = r.app();
    let id = kid(&r);
    let p = format!("/api/admin/profiles/kid/{id}");
    let t = json!({"tags": ["VIP ", "vip", "late  Pickup"]}).to_string();
    let (s, v) = call(&app, "PUT", &format!("{p}/tags"), "staff", t.as_bytes()).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["tags"], json!(["late pickup", "vip"]));
    let bad = json!({"tags": ["<script>"]}).to_string();
    assert_eq!(
        call(&app, "PUT", &format!("{p}/tags"), "staff", bad.as_bytes())
            .await
            .0,
        422
    );
    let b = json!({"body": NOTE}).to_string();
    call(&app, "POST", &format!("{p}/notes"), "admin", b.as_bytes()).await;

    let (s, v) = call(&app, "GET", &p, "staff", b"").await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["tags"], json!(["late pickup", "vip"]));
    assert!(v["tag_options"].as_array().unwrap().contains(&json!("vip")));
    assert_eq!(v["guardian"]["id"], "ada");
    let log = r.log();
    let has = |who: &str, what: &str, kind: &str| {
        log.iter()
            .any(|e| e.0 == who && e.1 == id && e.2 == what && e.3 == kind)
    };
    assert!(has("staff", "tags.set", "change"));
    assert!(has("admin", "note.add", "change"));
    assert!(has("staff", "profile.view", "view"));
    let viewers = v["viewers"].as_array().unwrap();
    assert!(viewers
        .iter()
        .any(|w| w["action"] == "profile.view" && w["change"] == false));
    assert!(viewers
        .iter()
        .any(|w| w["action"] == "tags.set" && w["change"] == true));
}
