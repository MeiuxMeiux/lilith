// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

use std::path::Path;

use super::{BrandError, BrandPack};

/// A fixture pack that is no real app's.
const GOOD: &str = r##"{
  "schema": 1, "product": "Meiux Test", "title": "Meiux Test - Window",
  "colours": { "host_bg": "#0A0b10" },
  "icons": ["png/32.png", "png/128.png"], "icns": null, "ico": "app.ico",
  "about": { "short_description": "A test app", "category": "Utility" }
}"##;

fn with(from: &str, to: &str) -> Result<BrandPack, BrandError> {
    assert!(GOOD.contains(from), "fixture lacks {from}");
    BrandPack::parse(&GOOD.replace(from, to))
}

#[test]
fn a_good_pack_parses_with_default_nsis_art() {
    let pack = BrandPack::parse(GOOD).unwrap();
    assert_eq!(pack.host_bg(), [0x0a, 0x0b, 0x10]);
    assert_eq!(pack.nsis, super::Nsis::default());
    assert_eq!(
        pack.files(),
        vec![("icons", "png/32.png"), ("icons", "png/128.png"), ("ico", "app.ico")]
    );
}

#[test]
fn bad_packs_are_refused_with_the_field_named() {
    let cases = [
        (with("\"schema\": 1", "\"schema\": 2"), "schema 2 is not 1"),
        (with("\"Meiux Test\"", "\" \""), "`product` is empty"),
        (with("A test app", ""), "`about.short_description` is empty"),
        (with("#0A0b10", "#0c0b1"), "`colours.host_bg` = \"#0c0b1\" is not #rrggbb"),
        (with("#0A0b10", "0c0b10"), "`colours.host_bg`"),
        (with("#0A0b10", "#0c0b1g"), "`colours.host_bg`"),
        (with("[\"png/32.png\", \"png/128.png\"]", "[]"), "`icons` is empty"),
        (with("png/128.png", "/abs/128.png"), "`icons` = \"/abs/128.png\" is not a relative"),
        (with("png/128.png", "png\\\\128.png"), "`icons`"),
        (with("png/128.png", "C:/x.png"), "`icons`"),
        (with("app.ico", "app.png"), "`ico` = \"app.png\""),
        (with("\"icns\": null", "\"icns\": \"\""), "`icns` = \"\""),
        (with("\"icns\": null", "\"icon\": null"), "unknown field `icon`"),
        (with("\"category\": \"Utility\"", "\"category\": 3"), "invalid type"),
        (BrandPack::parse("{"), "brand.json: EOF"),
    ];
    for (got, want) in cases {
        let msg = got.expect_err(want).to_string();
        assert!(msg.starts_with("brand.json"), "{msg}");
        assert!(msg.contains(want), "{msg:?} lacks {want:?}");
    }
}

#[test]
fn nsis_art_paths_are_checked_too() {
    let art = r#""nsis": { "header_image": "../x\\y.bmp" }, "about""#;
    let err = with("\"about\"", art).unwrap_err();
    assert_eq!(err, BrandError::Path("nsis.header_image", "../x\\y.bmp".into()));
}

#[test]
fn load_names_a_missing_file() {
    let dir = std::env::temp_dir().join(format!("meiux-brand-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("png")).unwrap();
    std::fs::write(dir.join("brand.json"), GOOD).unwrap();
    for f in ["png/32.png", "png/128.png"] {
        std::fs::write(dir.join(f), b"x").unwrap();
    }
    let err = BrandPack::load(&dir).unwrap_err();
    assert_eq!(err, BrandError::Missing("ico", dir.join("app.ico")));
    std::fs::write(dir.join("app.ico"), b"x").unwrap();
    assert!(BrandPack::load(&dir).is_ok());
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(matches!(BrandPack::load(&dir), Err(BrandError::Json(_))));
}

#[test]
fn tauri_icons_are_relative_to_the_conf_dir() {
    let mut pack = BrandPack::parse(GOOD).unwrap();
    pack.icns = Some("../../apps/x/src-tauri/icons/icon.icns".into());
    let got = pack.tauri_icons(Path::new("/r/packages/brand"), Path::new("/r/apps/x/src-tauri/./"));
    let want = [
        "../../../packages/brand/png/32.png",
        "../../../packages/brand/png/128.png",
        "icons/icon.icns",
        "../../../packages/brand/app.ico",
    ];
    assert_eq!(got, want);
}

#[test]
fn rust_consts_are_valid_literals() {
    let mut pack = BrandPack::parse(GOOD).unwrap();
    pack.title = "A \u{2014} \"quoted\"".into();
    let src = pack.rust_consts();
    assert!(src.contains("pub const PRODUCT: &str = \"Meiux Test\";\n"), "{src}");
    assert!(src.contains("pub const TITLE: &str = \"A \u{2014} \\\"quoted\\\"\";\n"), "{src}");
    assert!(src.contains("pub const HOST_BG: [u8; 3] = [0x0a, 0x0b, 0x10];\n"), "{src}");
}
