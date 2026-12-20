//! L1-09: `GET /brand/{file}` serves the icon files brand.toml `[head]` names, from the
//! product's `brand/` dir (SVG typed, nosniff, under the kernel CSP: no inline script), and nothing else there: the
//! brand.toml itself, an unnamed file and a named non-icon are 404. Its own [[test]] binary
//! (Cargo.toml): the icon set is process-wide, so another test's boot cannot swap it mid-test.
#![cfg(feature = "content")]

mod rig;

use rig::{reboot, Rig, SHELL_JS, TOML};

const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\"><circle cx=\"16\" cy=\"16\" r=\"15\"/></svg>";
const BRAND: &str =
    "name = \"Nocturne\"\n[head]\nicon = \"/brand/icon.svg\"\nmanifest = \"/brand/notes.txt\"\n";

fn product(brand: Option<&str>) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let put = |p: &str, b: &str| std::fs::write(dir.path().join(p), b).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    std::fs::create_dir(dir.path().join("brand")).unwrap();
    put("lilith.toml", TOML);
    put("dist/li-admin-shell.js", SHELL_JS);
    put("brand/icon.svg", SVG);
    put("brand/notes.txt", "private notes");
    put("brand/other.svg", SVG);
    if let Some(b) = brand {
        put("brand/brand.toml", b);
    }
    reboot(dir)
}

#[tokio::test]
async fn named_icons_are_served_and_nothing_else_in_brand_is() {
    let r = product(Some(BRAND));
    let (code, res, body) = r.call("GET", "/brand/icon.svg", None, false, None).await;
    assert_eq!((code, body.as_str()), (200, SVG));
    let h = res.headers();
    assert_eq!(h["content-type"], "image/svg+xml");
    assert_eq!(h["x-content-type-options"], "nosniff");
    let csp = h["content-security-policy"].to_str().unwrap();
    assert!(
        csp.contains("script-src 'self';") && !csp.contains("unsafe"),
        "{csp}"
    );
    for no in [
        "brand.toml",
        "notes.txt",
        "other.svg",
        "missing.svg",
        "..%2Flilith.toml",
    ] {
        let url = format!("/brand/{no}");
        assert_eq!(r.call("GET", &url, None, false, None).await.0, 404, "{url}");
    }

    let bare = product(None);
    let (code, ..) = bare.call("GET", "/brand/icon.svg", None, false, None).await;
    assert_eq!(code, 404, "no brand.toml = no icons");
}
