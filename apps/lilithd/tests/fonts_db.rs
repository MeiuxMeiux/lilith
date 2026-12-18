//! BETA-UP-03 (U7): the `fonts` row is the serving truth (no row = 404 even when the file
//! exists, bytes that no longer match the row = 404); one `font.upload` audit row per new
//! font (actor, family, sha, size, never bytes) and the chain verifies; over the
//! per-product quota = 507 JSON with nothing written.

mod fonts_form;
use crate::rig;

use axum::body::Body;
use axum::http::Request;
use fonts_form::{form, post, woff2};
use lilith_kernel::audit::{verify, Verdict};
use lilithd::fonts::db::QUOTA;
use rig::{parse, rig, Rig};
use serde_json::Value;

async fn get(r: &Rig, path: &str) -> (u16, Option<String>, String) {
    let req = Request::get(path).body(Body::empty()).unwrap();
    let (code, res, text) = r.send(req).await;
    let ct = res
        .headers()
        .get("content-type")
        .map(|v| v.to_str().unwrap().to_string());
    (code, ct, text)
}

/// `(actor, target, data)` of every `font.upload` row, oldest first.
fn uploads(r: &Rig) -> Vec<(String, String, Value)> {
    let q = "SELECT actor, target, data FROM audit_log WHERE action = 'font.upload' ORDER BY seq";
    let raw: Vec<(String, String, String)> = r.booted.state.store.read(|c| c.all(q, [])).unwrap();
    raw.into_iter()
        .map(|(a, t, d)| (a, t, serde_json::from_str(&d).unwrap()))
        .collect()
}

fn count(r: &Rig, sql: &str) -> i64 {
    r.booted
        .state
        .store
        .read(|c| c.one::<(i64,)>(sql, []))
        .unwrap()
        .0
}

#[tokio::test]
async fn the_row_serves_and_is_audited_a_bare_file_is_404() {
    let r = rig();
    let o = r.step_up(&r.owner());
    let ok = form("Nocturne Sans", "SIL OFL 1.1", &woff2());
    let (code, body) = post(&r, &o, true, ok.clone()).await;
    assert_eq!(code, 200, "{body}");
    let v = parse(&body);
    let (file, sha) = (v["file"].as_str().unwrap(), v["sha256"].as_str().unwrap());
    let (code, ct, _) = get(&r, file).await;
    assert_eq!(
        (code, ct.as_deref()),
        (200, Some("font/woff2")),
        "the row serves"
    );
    assert_eq!(post(&r, &o, true, ok).await.0, 200, "same bytes: no-op");

    let rows = uploads(&r);
    assert_eq!(rows.len(), 1, "one audit row per new font: {rows:?}");
    let (actor, target, data) = &rows[0];
    assert_eq!(
        (actor.as_str(), target.as_str()),
        (o.user.to_string().as_str(), "Nocturne Sans")
    );
    assert_eq!(data["sha256"], sha);
    assert_eq!(data["size"], woff2().len());
    assert!(data.to_string().len() < 300, "never bytes: {data}");
    let v = verify(&r.booted.state.store).unwrap();
    assert!(matches!(v, Verdict::Intact { .. }), "{v:?}");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM font_licences"), 1);

    let dir = r.dir.path().join("data/fonts");
    std::fs::write(dir.join("stray.0123456789abcdef.woff2"), woff2()).unwrap();
    for path in [
        "/fonts/stray.0123456789abcdef.woff2",
        "/fonts/stray.0123456789abcdef.woff2.licence.txt",
        "/fonts/nope.woff2",
    ] {
        assert_eq!(get(&r, path).await.0, 404, "{path}: no row = 404");
    }
    let name = &file["/fonts/".len()..];
    let mut bad = woff2();
    bad[60] ^= 1;
    std::fs::write(dir.join(name), bad).unwrap();
    assert_eq!(get(&r, file).await.0, 404, "bytes no longer match the row");
}

#[tokio::test]
async fn over_the_quota_is_507_and_nothing_is_written() {
    let r = rig();
    let o = r.step_up(&r.owner());
    let size = QUOTA - woff2().len() as i64 + 1;
    r.booted
        .state
        .store
        .write(|c| {
            c.execute(
                "INSERT INTO fonts (name, sha256, family, size, uploaded_by, created_ms)
                 VALUES ('old.woff2', 'x', 'Nocturne Old', ?1, 'test', 0)",
                [size],
            )
        })
        .unwrap();
    let (code, body) = post(&r, &o, true, form("Nocturne Sans", "OFL", &woff2())).await;
    let v = parse(&body);
    assert_eq!(
        (code, v["error"].as_str()),
        (507, Some("font_quota")),
        "{body}"
    );
    assert_eq!(
        (v["used"].as_i64(), v["quota"].as_i64()),
        (Some(size), Some(QUOTA))
    );
    assert!(!r.dir.path().join("data/fonts").exists(), "no file written");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM fonts"), 1, "no row written");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM font_licences"), 0);
    assert!(uploads(&r).is_empty(), "no audit row");
}
