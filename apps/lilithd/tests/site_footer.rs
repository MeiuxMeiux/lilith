//! FOOTER-COPY: brand/brand.toml `[footer]` blurb + legal reach the public footer of
//! every page, escaped as plain text; without them the footer is unchanged; an oversized
//! file is ignored whole (footer = config name only).
#![cfg(feature = "content")]

use crate::rig;

use std::path::Path;
use std::sync::Arc;

use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Portable, RenderCfg};
use rig::{reboot, Rig, SHELL_JS, TOML};

const BLURB: &str =
    "<p class=\"li-site-blurb\">Nocturne is a sample &lt;script&gt;x&lt;/script&gt; product.</p>";
const LEGAL: &str = "<small class=\"li-site-legal\">Sample content &amp; fixtures only.</small>";
const WITH_COPY: &str = "name = \"Nocturne Co\"\n[colors]\ntext = \"#fff\"\n[footer]\nblurb = \"Nocturne is a sample <script>x</script> product.\"\nlegal = \"Sample content & fixtures only.\"\n";

/// A booted product with `brand` as brand/brand.toml, content on, the nocturne-site
/// fixture imported (so `/` and nested pages exist).
async fn product(brand: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lilith.toml"), TOML).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    std::fs::write(dir.path().join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    std::fs::create_dir(dir.path().join("brand")).unwrap();
    std::fs::write(dir.path().join("brand/brand.toml"), brand).unwrap();
    let r = reboot(dir);
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne-site");
    let folder = r.dir.path().join("import");
    assert_eq!(convert(&fixture, &folder).unwrap(), 6);
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let port = Portable::new(r.booted.state.store.clone(), clock, RenderCfg::default());
    assert_eq!(port.import(&folder).unwrap().added.len(), 6);
    r
}

/// The `<footer>…</footer>` of `path` (served 200).
async fn footer(r: &Rig, path: &str) -> String {
    let (code, _, html) = r.call("GET", path, None, false, None).await;
    assert_eq!(code, 200, "{path}: {html}");
    let (a, b) = (
        html.find("<footer").unwrap(),
        html.find("</footer>").unwrap(),
    );
    html[a..b + "</footer>".len()].to_string()
}

#[tokio::test]
async fn blurb_and_legal_show_escaped_on_every_page_and_absent_is_unchanged() {
    let r = product(WITH_COPY).await;
    let plain = product("name = \"Nocturne Co\"\n").await;
    for path in ["/", "/features", "/waitlist"] {
        let f = footer(&r, path).await;
        let start = "<footer class=\"li-site-footer\"><p>Nocturne Co</p>";
        assert!(f.starts_with(&format!("{start}{BLURB}")), "{path}: {f}");
        assert!(f.ends_with(&format!("{LEGAL}</footer>")), "{path}: {f}");
        assert!(!f.contains("<script"), "{path}: raw script: {f}");
        let before = footer(&plain, path).await;
        assert!(!before.contains("li-site-blurb") && !before.contains("li-site-legal"));
        let stripped = f.replace(BLURB, "").replace(LEGAL, "");
        assert_eq!(stripped, before, "{path}: copy is the only difference");
    }
}

#[tokio::test]
async fn oversized_brand_file_leaves_the_config_name_only() {
    let big = format!("{WITH_COPY}#{}\n", "y".repeat(16 * 1024));
    let r = product(&big).await;
    let f = footer(&r, "/features").await;
    assert!(
        f.starts_with("<footer class=\"li-site-footer\"><p>Nocturne</p><nav"),
        "{f}"
    );
    assert!(
        !f.contains("li-site-blurb") && !f.contains("li-site-legal"),
        "{f}"
    );
}

/// FOOTER-STYLE: the served site sheet styles both copy classes from tokens only.
#[tokio::test]
async fn served_css_styles_blurb_and_legal_from_tokens() {
    let r = product(WITH_COPY).await;
    let (code, _, html) = r.call("GET", "/", None, false, None).await;
    assert_eq!(code, 200, "{html}");
    let at = html.find("href=\"/assets/skin").expect("skin sheet link") + 6;
    let href = &html[at..at + html[at..].find('"').unwrap()];
    let (code, _, css) = r.call("GET", href, None, false, None).await;
    assert_eq!(code, 200, "{href}");
    // The base sheet is served minified (DS-99).
    for sel in [".li-site-footer .li-site-blurb{", ".li-site-legal{"] {
        let at = css.find(sel).unwrap_or_else(|| panic!("{sel} missing"));
        let rule = &css[at..at + css[at..].find('}').unwrap()];
        assert!(
            rule.contains("overflow-wrap:anywhere"),
            "wraps at 360 px: {rule}"
        );
        assert!(!rule.contains('#'), "raw hex in {rule}");
        for f in ["rgb", "hsl", "oklch", "color-mix", "font-family"] {
            assert!(!rule.contains(f), "{f} in {rule}");
        }
    }
    // Measure in ch; the legal line is smaller and inherits the footer's --li-muted colour.
    assert!(css.contains("max-width:60ch") && css.contains("flex:1 0 100%;font-size:0.8rem"));
}
