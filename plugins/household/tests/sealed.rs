//! Sealed medical detail: no plaintext at rest, a reason for every staff read, and an
//! access-log row (plus the host audit) for each read.

mod common;

use common::web::call;
use common::{rig, NOTES};
use lilith_plugin_household::kids::NewKid;
use serde_json::json;

fn seed(r: &common::Rig) -> String {
    let k = NewKid {
        display_name: "Wren Nocturne".into(),
        birth_year: 2016,
        has_allergy: true,
        dietary: vec![],
    };
    let id = r.h.add_kid("ada", &k).unwrap();
    r.h.set_notes("ada", &id, NOTES).unwrap();
    id
}

#[test]
fn the_sealed_column_is_a_blob_and_the_files_hold_no_plaintext() {
    let r = rig();
    let id = seed(&r);
    let ty: (String,) = r
        .store
        .read(|c| {
            c.one(
        "SELECT type FROM pragma_table_info('household_dependents') WHERE name = 'notes_sealed'",
        [])
        })
        .unwrap();
    assert_eq!(ty.0, "BLOB");
    let raw: (Vec<u8>,) = r
        .store
        .read(|c| {
            c.one(
                "SELECT notes_sealed FROM household_dependents WHERE id = ?1",
                [&id],
            )
        })
        .unwrap();
    assert!(raw.0.starts_with(b"SEALv1"));
    let files = r.raw();
    assert!(!files.is_empty());
    let needle = b"epipen";
    assert!(
        !files.windows(needle.len()).any(|w| w == needle),
        "plaintext on disk"
    );
}

#[tokio::test]
async fn a_medical_read_needs_the_permission_and_a_reason() {
    let r = rig();
    let id = seed(&r);
    let app = r.app();
    let uri = format!("/api/admin/dependents/{id}/medical");
    let why = json!({"reason": "pickup check, Nocturne run 4"}).to_string();
    assert_eq!(
        call(&app, "POST", &uri, "staff", why.as_bytes()).await.0,
        403
    );
    assert_eq!(call(&app, "POST", &uri, "ada", why.as_bytes()).await.0, 403);
    for bad in [json!({}), json!({"reason": ""}), json!({"reason": "short"})] {
        let (s, v) = call(&app, "POST", &uri, "nurse", bad.to_string().as_bytes()).await;
        assert_eq!(
            (s.as_u16(), v["error"].as_str()),
            (422, Some("reason_required"))
        );
    }
    assert!(
        r.log().iter().all(|l| l.2 != "medical.read"),
        "refusals read nothing"
    );
    let (s, v) = call(&app, "POST", &uri, "nurse", why.as_bytes()).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["notes"], NOTES);
    assert_eq!(v["logged_at"], "2026-12-08T12:00:00Z");
    let (s, _) = call(
        &app,
        "POST",
        "/api/admin/dependents/nope/medical",
        "nurse",
        why.as_bytes(),
    )
    .await;
    assert_eq!(s, 404);
}

#[test]
fn every_sealed_read_writes_a_log_row_and_an_audit_event() {
    let r = rig();
    let id = seed(&r);
    for i in 0..3 {
        let (notes, _) =
            r.h.medical("nurse", &id, &format!("allergy check {i}"))
                .unwrap();
        assert_eq!(notes, NOTES);
    }
    let reads: Vec<_> = r
        .log()
        .into_iter()
        .filter(|l| l.2 == "medical.read")
        .collect();
    assert_eq!(reads.len(), 3);
    assert_eq!(
        reads[2],
        (
            "nurse".into(),
            id.clone(),
            "medical.read".into(),
            "view".into(),
            "allergy check 2".into()
        )
    );
    let audited = r
        .audit
        .lock()
        .unwrap()
        .iter()
        .filter(|a| a.1 == "household.medical.read" && a.2 == id)
        .count();
    assert_eq!(audited, 3);
}

#[test]
fn a_sealed_blob_moved_to_another_row_does_not_open() {
    let r = rig();
    let a = seed(&r);
    let k = NewKid {
        display_name: "Ash Nocturne".into(),
        birth_year: 2017,
        has_allergy: false,
        dietary: vec![],
    };
    let b = r.h.add_kid("ada", &k).unwrap();
    r.store
        .write(|c| {
            c.execute(
                "UPDATE household_dependents SET notes_sealed = \
         (SELECT notes_sealed FROM household_dependents WHERE id = ?1) WHERE id = ?2",
                [&a, &b],
            )
        })
        .unwrap();
    assert!(r.h.medical("nurse", &b, "moved blob check").is_err());
}
