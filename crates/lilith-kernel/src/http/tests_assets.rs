//! Static asset tests: hashed names served immutable, everything else 404.

use super::tests::{get, hdr, opts, text};
use super::*;
use axum::http::StatusCode;
use std::{fs, path::Path};

#[test]
fn hashed_name_rule() {
    assert!(is_hashed_name("app.3f9a1c2b.js"));
    assert!(is_hashed_name("li-kit.0123456789abcdef.css"));
    for bad in [
        "app.js",
        "app.3F9A1C2B.js",
        "app.3f9a1c.js",
        ".app.3f9a1c2b.js",
        "a.b.3f9a1c2b.js",
        "..",
        "app.3f9a1c2b.",
        "app.3f9a1c2b.js/x",
    ] {
        assert!(!is_hashed_name(bad), "{bad}");
    }
}

/// A temp asset dir, removed file by file (never recursively).
struct Assets(std::path::PathBuf, Vec<&'static str>);

impl Assets {
    fn new(files: Vec<&'static str>) -> Self {
        let dir = std::env::temp_dir().join(format!("lilith-assets-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for f in &files {
            fs::write(dir.join(f), b"export {};").unwrap();
        }
        Self(dir, files)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Assets {
    fn drop(&mut self) {
        for f in &self.1 {
            let _ = fs::remove_file(self.0.join(f));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[tokio::test]
async fn hashed_assets_are_immutable_unhashed_404() {
    let dir = Assets::new(vec!["app.3f9a1c2b.js", "app.js"]);
    let o = HttpOptions {
        assets_dir: Some(dir.path().to_path_buf()),
        ..opts()
    };
    let res = get(app(&o), "/assets/app.3f9a1c2b.js").await;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(hdr(&res, "cache-control").contains("immutable"));
    assert!(hdr(&res, "content-type").starts_with("text/javascript"));
    assert_secure(&res);
    assert_eq!(text(res).await, "export {};");
    for uri in [
        "/assets/app.js",
        "/assets/gone.0000aaaa.js",
        "/assets/..%2Fx.0000aaaa.js",
    ] {
        assert_eq!(
            get(app(&o), uri).await.status(),
            StatusCode::NOT_FOUND,
            "{uri}"
        );
    }
    let none = get(app(&opts()), "/assets/app.3f9a1c2b.js").await;
    assert_eq!(none.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn memory_assets_follow_the_hashed_name_rule() {
    let mut mem = MemAssets::new();
    mem.insert("skin.0123abcd.css".into(), b":root{}".to_vec().into());
    mem.insert("skin.css".into(), b"no".to_vec().into());
    let res = get(
        app_with_assets(&opts(), mem.clone()),
        "/assets/skin.0123abcd.css",
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(hdr(&res, "content-type").starts_with("text/css"));
    assert!(hdr(&res, "cache-control").contains("immutable"));
    assert_secure(&res);
    assert_eq!(text(res).await, ":root{}");
    let unhashed = get(app_with_assets(&opts(), mem), "/assets/skin.css").await;
    assert_eq!(unhashed.status(), StatusCode::NOT_FOUND);
}
