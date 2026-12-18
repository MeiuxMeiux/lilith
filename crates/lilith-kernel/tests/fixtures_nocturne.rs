//! Parses every Nocturne fixture file and checks the page set.
use std::{fs, path::PathBuf};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne")
}

fn parse(rel: &str) -> toml::Table {
    let text = fs::read_to_string(dir().join(rel)).expect("read fixture");
    text.parse().expect("valid toml")
}

#[test]
fn brand_and_copy_parse() {
    let b = parse("brand.toml");
    assert_eq!(b["name"].as_str(), Some("Nocturne"));
    for k in ["palette", "fonts"] {
        assert!(b[k].is_table(), "{k}");
    }
    assert!(b["palette"]
        .as_table()
        .unwrap()
        .values()
        .all(|v| v.as_str().is_some_and(|s| s.starts_with('#'))));
    parse("copy.toml");
}

#[test]
fn six_pages_parse() {
    let mut slugs = Vec::new();
    for e in fs::read_dir(dir().join("pages")).unwrap() {
        let p = e.unwrap().path();
        let t = parse(&format!(
            "pages/{}",
            p.file_name().unwrap().to_str().unwrap()
        ));
        assert!(t["title"].is_str() && t["blocks"].as_array().is_some_and(|a| !a.is_empty()));
        slugs.push(t["slug"].as_str().unwrap().to_string());
    }
    slugs.sort();
    assert_eq!(
        slugs,
        [
            "about",
            "changelog",
            "contact",
            "features",
            "home",
            "pricing"
        ]
    );
}

#[test]
fn mark_is_inert_svg() {
    let s = fs::read_to_string(dir().join("mark.svg"))
        .unwrap()
        .to_lowercase();
    assert!(s.starts_with("<svg"));
    for bad in [
        "<script", "href", "http://", "https://", "onload", "<style", "<image",
    ] {
        assert!(
            !s.replace("http://www.w3.org/2000/svg", "").contains(bad),
            "{bad}"
        );
    }
}
