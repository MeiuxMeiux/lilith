//! W4-05b site settings API: read, update (validated contact, IndexNow switch), rotate;
//! settings.edit live, CSRF on writes, each write audited and saved as a new revision.
#![cfg(feature = "content")]

use crate::rig;

use rig::{parse, rig, Rig, Who};

const PATH: &str = "/admin/api/site/settings";
const ROTATE: &str = "/admin/api/site/settings/indexnow/rotate";

fn count(r: &Rig, sql: &str) -> i64 {
    let store = &r.booted.state.store;
    store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
}
const REVS: &str = "SELECT count(*) FROM plugin_settings_revs WHERE plugin = 'site'";
const AUDIT: &str = "SELECT count(*) FROM audit_log WHERE action LIKE 'site.%'";

async fn put(r: &Rig, w: &Who, csrf: bool, body: &str) -> (u16, serde_json::Value) {
    let (code, _, text) = r.call("PUT", PATH, Some(w), csrf, Some(body)).await;
    (code, parse(&text))
}

#[tokio::test]
async fn owner_reads_then_updates_and_security_txt_follows() {
    let r = rig();
    let o = r.owner();
    let (code, _, text) = r.call("GET", PATH, Some(&o), false, None).await;
    let v = parse(&text);
    assert_eq!(code, 200, "{text}");
    assert_eq!(
        (v["security_contact"].as_str(), v["indexnow"].as_bool()),
        (Some(""), Some(false))
    );
    assert!(v["key"].is_null() && v["key_url"].is_null());
    let body = r#"{"security_contact":"mailto:security@nocturne.example","indexnow":true}"#;
    let (code, v) = put(&r, &o, true, body).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["security_contact"], "mailto:security@nocturne.example");
    assert_eq!(v["indexnow"], true);
    let key = v["key"]
        .as_str()
        .expect("switching on makes a key")
        .to_string();
    assert_eq!(v["key_url"], format!("http://localhost/{key}.txt"));
    assert_eq!((count(&r, REVS), count(&r, AUDIT)), (1, 1));
    let (code, _, txt) = r
        .call("GET", "/.well-known/security.txt", None, false, None)
        .await;
    assert!(code == 200 && txt.starts_with("Contact: mailto:security@nocturne.example"));
    let off = r#"{"security_contact":"","indexnow":false}"#;
    let (code, v) = put(&r, &o, true, off).await;
    assert_eq!(
        (code, v["indexnow"].as_bool(), v["key"].as_str()),
        (200, Some(false), Some(key.as_str()))
    );
    assert_eq!(
        (count(&r, REVS), count(&r, AUDIT)),
        (2, 2),
        "a new revision, not an overwrite"
    );
    let (code, _, _) = r
        .call("GET", "/.well-known/security.txt", None, false, None)
        .await;
    assert_eq!(code, 404, "cleared contact = no file");
}

#[tokio::test]
async fn bad_contact_is_422_and_saves_nothing() {
    let r = rig();
    let o = r.owner();
    for bad in [
        "http://nocturne.example",
        "mailto:a@b",
        "security at nocturne",
    ] {
        let body = format!(r#"{{"security_contact":"{bad}","indexnow":false}}"#);
        let (code, v) = put(&r, &o, true, &body).await;
        assert_eq!(
            (code, v["error"].as_str()),
            (422, Some("bad_contact")),
            "{bad}"
        );
    }
    assert_eq!((count(&r, REVS), count(&r, AUDIT)), (0, 0));
}

#[tokio::test]
async fn writes_need_csrf_and_settings_edit() {
    let r = rig();
    let o = r.owner();
    let ed = r.editor(&o);
    let body = r#"{"security_contact":"","indexnow":true}"#;
    assert_eq!(put(&r, &o, false, body).await.0, 403, "no CSRF");
    assert_eq!(r.call("POST", ROTATE, Some(&o), false, None).await.0, 403);
    let (code, v) = put(&r, &ed, true, body).await;
    assert_eq!((code, v["error"].as_str()), (403, Some("forbidden")));
    assert_eq!(r.call("GET", PATH, Some(&ed), false, None).await.0, 403);
    assert_eq!(r.call("POST", ROTATE, Some(&ed), true, None).await.0, 403);
    assert_eq!(r.call("GET", PATH, None, false, None).await.0, 401);
    assert_eq!((count(&r, REVS), count(&r, AUDIT)), (0, 0));
}

#[tokio::test]
async fn rotate_changes_the_key_file() {
    let r = rig();
    let o = r.owner();
    let (_, _, text) = r.call("POST", ROTATE, Some(&o), true, None).await;
    let k1 = parse(&text)["key"].as_str().unwrap().to_string();
    let (code, _, body) = r
        .call("GET", &format!("/{k1}.txt"), None, false, None)
        .await;
    assert_eq!((code, body.as_str()), (200, k1.as_str()));
    let (code, _, text) = r.call("POST", ROTATE, Some(&o), true, None).await;
    let v = parse(&text);
    let k2 = v["key"].as_str().unwrap().to_string();
    assert_eq!(code, 200);
    assert_ne!(k1, k2);
    assert_eq!(v["key_url"], format!("http://localhost/{k2}.txt"));
    assert_eq!(
        r.call("GET", &format!("/{k1}.txt"), None, false, None)
            .await
            .0,
        404
    );
    let (code, _, body) = r
        .call("GET", &format!("/{k2}.txt"), None, false, None)
        .await;
    assert_eq!((code, body.as_str()), (200, k2.as_str()));
    assert_eq!((count(&r, REVS), count(&r, AUDIT)), (2, 2));
}
