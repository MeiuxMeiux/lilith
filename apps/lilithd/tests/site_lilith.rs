//! BETA-SITE-01/02: the sample site (fixtures/nocturne-site) through the real app. The
//! fixture converts and imports as six published pages; each serves 200 with a CSP and
//! no inline script, the nav follows copy.toml, the footer names the brand from the
//! product's brand/brand.toml (not the config name), and no CTA points at /pricing.
#![cfg(feature = "content")]

use crate::rig;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Portable, RenderCfg};
use rig::{reboot, Rig, SHELL_JS, TOML};

const PAGES: [(&str, &str); 6] = [
    ("/", "Nocturne Studio"),
    ("/features", "Features"),
    ("/why-tauri", "Why Tauri 2"),
    ("/changelog", "Changelog"),
    ("/roadmap", "Roadmap"),
    ("/waitlist", "Waitlist"),
];

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne-site")
}

/// A product dir with the fixture's brand.toml in `brand/`, booted, content on, the
/// site imported. `brand = false` leaves the brand folder out.
async fn lilith(brand: bool) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lilith.toml"), TOML).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    std::fs::write(dir.path().join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    if brand {
        std::fs::create_dir(dir.path().join("brand")).unwrap();
        std::fs::copy(
            fixture().join("brand.toml"),
            dir.path().join("brand/brand.toml"),
        )
        .unwrap();
    }
    let r = reboot(dir);
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let folder = r.dir.path().join("import");
    assert_eq!(convert(&fixture(), &folder).unwrap(), 6);
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let port = Portable::new(r.booted.state.store.clone(), clock, RenderCfg::default());
    let report = port.import(&folder).unwrap();
    assert_eq!(report.added.len(), 6, "{report:?}");
    r
}

/// GET `path`: (status, body with `&#x2f;` decoded); asserts the CSP header.
async fn get(r: &Rig, path: &str) -> (u16, String) {
    let (code, res, text) = r.call("GET", path, None, false, None).await;
    let csp = res.headers().get("content-security-policy");
    assert!(csp.is_some_and(|v| !v.is_empty()), "{path}: CSP header");
    (code, text.replace("&#x2f;", "/"))
}

/// Every executable `<script>` has a `src` (JSON-LD is data, so it may be inline).
fn no_inline_script(path: &str, html: &str) {
    for (i, _) in html.match_indices("<script") {
        let tag = &html[i..html[i..].find('>').map_or(html.len(), |j| i + j)];
        let data = tag.contains("type=\"application/ld+json\"");
        assert!(
            data || tag.contains(" src="),
            "{path}: inline script: {tag}"
        );
    }
}

#[tokio::test]
async fn all_six_pages_serve_with_csp_brand_footer_and_no_pricing_cta() {
    let r = lilith(true).await;
    for (path, title) in PAGES {
        let (code, html) = get(&r, path).await;
        assert_eq!(code, 200, "{path}: {html}");
        assert!(html.contains(&format!("<title>{title}</title>")), "{path}");
        no_inline_script(path, &html);
        assert!(!html.contains("/pricing"), "{path}: no /pricing link");
        let foot = &html[html.find("<footer").unwrap()..html.find("</footer>").unwrap()];
        assert!(
            foot.contains("<p>Nocturne Studio</p>"),
            "{path}: brand footer: {foot}"
        );
    }
    let (_, home) = get(&r, "/").await;
    assert!(home.contains("One command, one complete product"));
    assert!(home.contains("href=\"/waitlist\""), "home CTA -> waitlist");
    let header = &home[home.find("<header").unwrap()..home.find("</header>").unwrap()];
    assert!(
        header.contains("href=\"/\">Nocturne</a>"),
        "header = config name"
    );
    let order: Vec<usize> = [
        "Features",
        "Why Tauri 2",
        "Changelog",
        "Roadmap",
        "Waitlist",
    ]
    .iter()
    .map(|l| {
        header
            .find(&format!(">{l}</a>"))
            .unwrap_or_else(|| panic!("{l}: {header}"))
    })
    .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "copy.toml nav order");
    let (_, wait) = get(&r, "/waitlist").await;
    let form = "href=\"/p/mail/lists/subscribe?list=waitlist\"";
    assert!(wait.contains(form), "waitlist -> subscribe form: {wait}");
}

#[tokio::test]
async fn no_brand_file_keeps_the_config_name_in_the_footer() {
    let r = lilith(false).await;
    let (code, html) = get(&r, "/features").await;
    assert_eq!(code, 200);
    assert!(html.contains("<footer class=\"li-site-footer\"><p>Nocturne</p>"));
}
