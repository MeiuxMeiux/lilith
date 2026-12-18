//! G9-04 OG image: title + skin over a derived background, deterministic, escaped;
//! and the whole local module stays off the network and paid paths.

use std::collections::BTreeMap;

use genart::local::og::{og_image, text_svg};
use genart::local::Palette;
use lilith_echo::render::Renderer;

fn palette(accent: &str) -> Palette {
    let t: BTreeMap<String, String> = [("accent".to_string(), accent.to_string())].into();
    Palette::from_tokens(&t)
}

#[test]
fn og_image_is_1200x630_and_stable_per_title_and_skin() {
    let r = Renderer::default();
    let p = palette("#b48cff");
    let a = og_image(&r, "Nocturne 2.0 is out", "Nocturne", &p).unwrap();
    assert_eq!(
        a,
        og_image(&r, "Nocturne 2.0 is out", "Nocturne", &p).unwrap()
    );
    let img = image::load_from_memory(&a).unwrap();
    assert_eq!((img.width(), img.height()), (1200, 630));
    assert_ne!(
        a,
        og_image(&r, "Nocturne 2.1 is out", "Nocturne", &p).unwrap()
    );
    assert_ne!(
        a,
        og_image(&r, "Nocturne 2.0 is out", "Nocturne", &palette("#2fbf71")).unwrap()
    );
    // Title pixels land on the background: the frame is not a flat mesh.
    let bare =
        genart::local::background::background(genart::local::Background::Mesh, 1200, 630, &p)
            .unwrap();
    assert_ne!(a, bare);
}

#[test]
fn og_text_is_escaped_and_has_no_image_or_script() {
    let svg = text_svg(
        "<script>alert(1)</script> & <image href=x>",
        "N&C",
        &Palette::default(),
    );
    assert!(!svg.contains("<script"), "{svg}");
    assert!(!svg.contains("<image"), "{svg}");
    assert!(
        svg.contains("&lt;script&gt;") && svg.contains("N&amp;C"),
        "{svg}"
    );
}

#[test]
fn local_module_imports_no_network_or_paid_path() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/local");
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        for line in src.lines().filter(|l| l.trim_start().starts_with("use ")) {
            for bad in [
                "providers",
                "budget",
                "caps",
                "egress",
                "Ctx",
                "ledger",
                "http",
            ] {
                assert!(!line.contains(bad), "{}: {line}", path.display());
            }
        }
    }
}
