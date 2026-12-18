//! H-01: lazy admin panel chunks. `dist/chunks/*.js` are served same-origin under their own
//! (Vite-hashed) names at /admin/assets/chunks/, immutable; unknown names and the bare
//! directory are 404; chunks are never linked from the page (only the entry is).

use axum::body::Body;
use axum::http::{header, Request};
use http_body_util::BodyExt;
use lilithd::ui;
use tower::ServiceExt;

const CHUNK: &str = "roles-Dq_F2-k9.js";

fn app() -> (tempfile::TempDir, ui::Assets) {
    let dir = tempfile::tempdir().unwrap();
    let dist = dir.path().join("dist");
    std::fs::create_dir_all(dist.join("chunks/nested")).unwrap();
    std::fs::write(
        dist.join("li-admin-shell.js"),
        "import'./chunks/core-x1.js';",
    )
    .unwrap();
    std::fs::write(dist.join("chunks").join(CHUNK), "export const roles=1;").unwrap();
    std::fs::write(dist.join("chunks/core-x1.js"), "export{};").unwrap();
    std::fs::write(dist.join("chunks/odd.name.js"), "x").unwrap();
    std::fs::write(dist.join("chunks/notes.txt"), "x").unwrap();
    let assets = ui::Assets::load(&dist).unwrap();
    (dir, assets)
}

async fn get(a: &ui::Assets, uri: &str) -> (u16, Option<String>, String) {
    let r = ui::routes(a.clone(), "Nocturne".into());
    let res = r
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let cc = res
        .headers()
        .get(header::CACHE_CONTROL)
        .map(|v| v.to_str().unwrap().to_string());
    let code = res.status().as_u16();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    (code, cc, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn chunk_is_served_immutable_by_its_own_name() {
    let (_d, a) = app();
    let (code, cc, body) = get(&a, &format!("/admin/assets/chunks/{CHUNK}")).await;
    assert_eq!(code, 200);
    assert_eq!(cc.as_deref(), Some("public, max-age=31536000, immutable"));
    assert_eq!(body, "export const roles=1;");
}

#[tokio::test]
async fn unknown_chunk_and_directory_are_404() {
    let (_d, a) = app();
    for uri in [
        "/admin/assets/chunks/roles-nope.js",
        "/admin/assets/chunks/",
        "/admin/assets/chunks",
        "/admin/assets/chunks/odd.name.js",
        "/admin/assets/chunks/notes.txt",
        "/admin/assets/chunks/nested",
        "/admin/assets/chunks/..",
    ] {
        assert_eq!(get(&a, uri).await.0, 404, "{uri}");
    }
}

#[tokio::test]
async fn page_links_the_entry_only() {
    let (_d, a) = app();
    let (code, _, page) = get(&a, "/admin").await;
    assert_eq!(code, 200);
    assert_eq!(page.matches("<script").count(), 1, "{page}");
    assert!(page.contains("/admin/assets/li-admin-shell."), "{page}");
    assert!(!page.contains("chunks/"), "{page}");
}
