//! Photos (consent for kids, type and size checked) and the retention purge: after the
//! season setting, sealed notes and photos go; ids, names and flags stay.

mod common;

use common::web::{call, PNG};
use common::{rig, DAY, NOTES, NOW};
use lilith_plugin_household::kids::NewKid;
use serde_json::json;

#[tokio::test]
async fn a_kid_photo_needs_consent_and_a_real_image() {
    let r = rig();
    let k = NewKid {
        display_name: "Wren Nocturne".into(),
        birth_year: 2016,
        has_allergy: false,
        dietary: vec![],
    };
    let id = r.h.add_kid("ada", &k).unwrap();
    let app = r.app();
    let (s, v) = call(
        &app,
        "POST",
        &format!("/api/dependents/{id}/photo"),
        "ada",
        PNG,
    )
    .await;
    assert_eq!(
        (s.as_u16(), v["error"].as_str()),
        (422, Some("consent_required"))
    );
    let uri = format!("/api/dependents/{id}/photo?consent=1");
    assert_eq!(call(&app, "POST", &uri, "bo", PNG).await.0, 403);
    let (s, v) = call(&app, "POST", &uri, "ada", b"{\"not\":\"an image\"}").await;
    assert_eq!((s.as_u16(), v["error"].as_str()), (415, Some("bad_type")));
    assert_eq!(call(&app, "POST", &uri, "ada", PNG).await.0, 200);
    assert_eq!(r.objects(), 1);
    let (_, me) = call(&app, "GET", "/api/me", "ada", b"").await;
    assert_eq!(
        me["dependents"][0]["photo"],
        json!({"consent_by": "ada", "consent_at": "2026-12-08"})
    );
}

#[tokio::test]
async fn purge_after_the_season_clears_sealed_fields_and_photos_keeping_ids() {
    let r = rig();
    let k = NewKid {
        display_name: "Wren Nocturne".into(),
        birth_year: 2016,
        has_allergy: true,
        dietary: vec!["vegan".into()],
    };
    let id = r.h.add_kid("ada", &k).unwrap();
    r.h.set_notes("ada", &id, NOTES).unwrap();
    r.h.kid_photo("ada", &id, true, PNG).unwrap();
    let (pid, _) = r.h.add_pickup("ada", "Mo Nocturne", "aunt").unwrap();
    r.h.pickup_photo("ada", &pid, &[PNG, b"-2"].concat())
        .unwrap();
    assert_eq!(r.objects(), 2);
    let app = r.app();
    assert_eq!(
        call(&app, "POST", "/api/admin/purge", "staff", b"").await.0,
        403
    );
    assert_eq!(r.h.purge("admin").unwrap(), 0, "no season set");
    let end = json!({"season_end_ms": NOW + 30 * DAY}).to_string();
    assert_eq!(
        call(&app, "PUT", "/api/admin/settings", "admin", end.as_bytes())
            .await
            .0,
        200
    );
    assert_eq!(r.h.purge("admin").unwrap(), 0, "season not over");
    r.set(NOW + 31 * DAY);
    let (s, v) = call(&app, "POST", "/api/admin/purge", "admin", b"").await;
    assert_eq!((s.as_u16(), v["purged"].as_u64()), (200, Some(2)));
    assert_eq!(r.objects(), 0);
    let row: (Option<Vec<u8>>, Option<String>, Option<i64>, i64) =
        r.store
            .read(|c| {
                c.one(
        "SELECT notes_sealed, photo_key, purged_at, has_allergy FROM household_dependents \
         WHERE id = ?1", [&id])
            })
            .unwrap();
    assert_eq!(row, (None, None, Some(NOW + 31 * DAY), 1));
    let me = r.h.me("ada").unwrap();
    assert_eq!(me["dependents"][0]["id"], id);
    assert_eq!(me["dependents"][0]["has_notes"], false);
    assert_eq!(me["dependents"][0]["dietary"], json!(["vegan"]));
    assert_eq!(r.h.purge("admin").unwrap(), 0, "already purged");
}
