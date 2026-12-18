//! W4-05: security.txt needs a saved, valid contact (404 otherwise, never invented);
//! the sdk JSON-LD builders parse as JSON with their required fields.
#![cfg(feature = "content")]

use crate::rig;

use lilith_sdk::meta::ld;
use rig::{rig, Rig};

const BASE: &str = "http://localhost";

async fn get(r: &Rig, path: &str) -> (u16, String, String) {
    let (code, res, text) = r.call("GET", path, None, false, None).await;
    let ct = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok());
    (code, ct.unwrap_or("").to_string(), text)
}

fn save_settings(r: &Rig, rev: i64, json: &str) {
    let q = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
             VALUES ('site', ?1, ?2, 0, 'nocturne-test')";
    let store = &r.booted.state.store;
    store
        .write(|c| c.execute(q, lilith_store::params![rev, json]).map(|_| ()))
        .unwrap();
}

#[tokio::test]
async fn security_txt_needs_a_saved_contact_and_never_invents_one() {
    let r = rig();
    let (code, _, body) = get(&r, "/.well-known/security.txt").await;
    assert_eq!(code, 404, "no contact, no file: {body}");
    assert!(!body.contains("Contact"));
    save_settings(&r, 1, r#"{"security_contact":"security at nocturne"}"#);
    assert_eq!(get(&r, "/.well-known/security.txt").await.0, 404, "invalid");
    save_settings(
        &r,
        2,
        r#"{"security_contact":"mailto:security@nocturne.example"}"#,
    );
    let (code, ct, body) = get(&r, "/.well-known/security.txt").await;
    assert_eq!((code, ct.as_str()), (200, "text/plain; charset=utf-8"));
    assert!(body.starts_with("Contact: mailto:security@nocturne.example\nExpires: 20"));
    assert!(body.contains(&format!("Canonical: {BASE}/.well-known/security.txt\n")));
    let bad = [
        "mailto:@x.example",
        "http://nocturne.example",
        "mailto:a@b",
        "https://x y.example",
    ];
    assert!(bad.iter().all(|v| !lilithd::site::security::contact_ok(v)));
    assert!(lilithd::site::security::contact_ok(
        "https://nocturne.example/security"
    ));
}

#[test]
fn jsonld_builders_parse_with_their_required_fields() {
    let checks = [
        (
            ld::organization("Nocturne", BASE, None),
            vec!["name", "url"],
        ),
        (ld::website("Nocturne", BASE), vec!["name", "url"]),
        (ld::person("Nocturne Writer", None), vec!["name"]),
        (
            ld::breadcrumbs(BASE, &[("Home", "/")]),
            vec!["itemListElement"],
        ),
    ];
    for (node, fields) in checks {
        let v: serde_json::Value = serde_json::from_str(&node.to_json()).unwrap();
        assert_eq!(v["@context"], "https://schema.org");
        assert_eq!(v["@type"], node.ty());
        for f in fields {
            assert!(!v[f].is_null(), "{}.{f}: {v}", node.ty());
        }
    }
}
