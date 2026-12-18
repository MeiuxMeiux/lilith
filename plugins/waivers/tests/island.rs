//! The signing island contract: the GET carries dependents and the attestation setting;
//! signing needs initials on key clauses and takes the pad's compact path or none; the
//! admin signed list and the stored copy.

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::web::{call, Fake};
use lilith_plugin_waivers::WaiversPlugin;
use lilith_sdk::Plugin;

const BODY: &str = "Nocturne runs are after dark.\n\n[initials] Staff may stop a run at any time.";

#[tokio::test]
async fn the_island_signs_with_initials_by_pad_or_typed_name() {
    let r = common::rig();
    let app = WaiversPlugin::new(r.w.clone(), Arc::new(Fake))
        .routes()
        .unwrap();
    r.w.create_doc("admin", "night-run", "Nocturne night run", true)
        .unwrap();
    r.w.publish(
        "admin",
        "night-run",
        BODY,
        lilith_plugin_waivers::Expiry::Days(365),
    )
    .unwrap();
    let cfg = r#"{"kind":"partner-pass","field_label":"Pass number","help":"On the card"}"#;
    assert_eq!(
        call(&app, "PUT", "/api/docs/night-run/attest", "ada", cfg)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, "PUT", "/api/docs/night-run/attest", "admin", cfg)
            .await
            .0,
        StatusCode::OK
    );
    let (_, g) = call(&app, "GET", "/api/docs/night-run", "ada", "").await;
    assert_eq!(g["dependents"][0]["id"], "ada:wren");
    assert_eq!(g["dependents"][0]["signed"], false);
    assert_eq!(
        (
            g["attest"]["kind"].as_str(),
            g["attest"]["required"].as_bool()
        ),
        (Some("partner-pass"), Some(true))
    );
    assert_eq!(
        call(&app, "GET", "/api/docs/night-run", "", "").await.1["dependents"],
        serde_json::json!([])
    );
    let url = "/api/docs/night-run/sign";
    let no_init =
        r#"{"n":1,"dependent":"ada:wren","typed_name":"Ada Nocturne","sig_path":"M12 30l3 1 4 0"}"#;
    let (code, e) = call(&app, "POST", url, "ada", no_init).await;
    assert_eq!(
        (code, e["error"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("bad_initials"))
    );
    let curve = r#"{"n":1,"dependent":"ada:wren","typed_name":"Ada","sig_path":"M1 1c2 2 3 3 4 4","initials":{"c2":"AN"}}"#;
    assert_eq!(
        call(&app, "POST", url, "ada", curve).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let pad = r#"{"n":1,"dependent":"ada:wren","typed_name":"Ada Nocturne","sig_path":"M12 30l3 1 4 0M500 180l-20 9","initials":{"c2":"AN"}}"#;
    let (code, s) = call(&app, "POST", url, "ada", pad).await;
    assert_eq!(code, StatusCode::OK, "{s}");
    let typed = r#"{"n":1,"dependent":"ada:kit","typed_name":"Ada Nocturne","sig_path":"","initials":{"c2":"AN"}}"#;
    assert_eq!(
        call(&app, "POST", url, "ada", typed).await.0,
        StatusCode::OK
    );
    assert_eq!(
        call(&app, "GET", "/api/docs/night-run", "ada", "").await.1["dependents"][0]["signed"],
        true
    );
    let doc_id: (String,) = r
        .store
        .read(|c| c.one("SELECT id FROM waivers_docs", []))
        .unwrap();
    let q = format!("/api/admin/signatures?doc={}&q=wren&expiry=all", doc_id.0);
    let (_, rows) = call(&app, "GET", &q, "admin", "").await;
    assert_eq!(rows["rows"].as_array().map(Vec::len), Some(1));
    assert_eq!(rows["rows"][0]["signer"], "Ada Nocturne");
    let q = format!("/api/admin/signatures?doc={}&expiry=expired", doc_id.0);
    assert_eq!(
        call(&app, "GET", &q, "admin", "").await.1["rows"],
        serde_json::json!([])
    );
    assert_eq!(
        call(&app, "GET", &q, "ada", "").await.0,
        StatusCode::FORBIDDEN
    );
    let pdf = r.w.pdf(s["id"].as_str().unwrap()).unwrap();
    let text = String::from_utf8_lossy(&pdf);
    assert!(
        pdf.starts_with(b"%PDF") && text.contains("c2=AN"),
        "initials on the copy"
    );
}
