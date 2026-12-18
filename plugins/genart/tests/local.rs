//! G9-04 free path: offline, deterministic, palette-driven, re-encoded like uploads.

// Shared helpers: this file uses only the fixture, not the async ones.
#[allow(unused_imports)]
use crate::common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::{Fx, Granting};
use genart::local::recolor::{duotone, remap};
use genart::local::{background, crop, derive, palette, Background, LocalError, Palette, Target};

fn tokens(accent: &str) -> BTreeMap<String, String> {
    [
        ("bg", "#101018"),
        ("surface", "#202030"),
        ("muted", "#8080a0"),
        ("accent", accent),
        ("text", "#f0f0f8"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

/// A grey ramp PNG, the kind of upload a remap starts from.
fn grey_png() -> Vec<u8> {
    let img = image::RgbImage::from_fn(64, 32, |x, y| {
        let v = u8::try_from((x * 4 + y) % 256).unwrap_or(0);
        image::Rgb([v, v, v])
    });
    genart::local::finish(&image::DynamicImage::ImageRgb8(img)).unwrap()
}

fn rgb(png: &[u8]) -> image::RgbaImage {
    image::load_from_memory(png).unwrap().to_rgba8()
}

#[test]
fn skin_palette_change_rederives_backgrounds_with_zero_egress() {
    // A ledger that would grant spend: still zero calls, because nothing asks.
    let fx = Fx::new(Arc::new(Granting::default()));
    let a = Palette::from_tokens(&tokens("#b48cff"));
    let b = Palette::from_tokens(&tokens("#2fbf71"));
    assert_ne!(a, b);
    let da = derive(&a, 320, 180, 7).unwrap();
    let db = derive(&b, 320, 180, 7).unwrap();
    assert_eq!(da.len(), 3);
    for ((ka, ba), (kb, bb)) in da.iter().zip(&db) {
        assert_eq!(ka, kb);
        if !matches!(ka, Background::Noise { .. }) {
            assert_ne!(ba, bb, "{ka:?} must follow the accent token");
        }
        assert_eq!(&ba[1..4], b"PNG");
    }
    assert_eq!(fx.sent(), 0, "the free path never touches egress");
    assert_eq!(fx.count("SELECT COUNT(*) FROM genart_calls"), 0);
}

#[test]
fn same_input_twice_is_same_bytes() {
    let p = Palette::from_tokens(&tokens("#b48cff"));
    assert_eq!(
        derive(&p, 200, 120, 42).unwrap(),
        derive(&p, 200, 120, 42).unwrap()
    );
    let n = |s| background::background(Background::Noise { seed: s }, 200, 120, &p).unwrap();
    assert_ne!(n(1), n(2), "seed changes the noise field");
    let src = grey_png();
    assert_eq!(remap(&src, &p).unwrap(), remap(&src, &p).unwrap());
    assert_eq!(duotone(&src, &p).unwrap(), duotone(&src, &p).unwrap());
    assert_eq!(
        crop::crop(&src, Target::Icon).unwrap(),
        crop::crop(&src, Target::Icon).unwrap()
    );
}

#[test]
fn duotone_ends_are_the_palette_extremes() {
    let p = Palette::from_tokens(&tokens("#b48cff"));
    let (dark, light) = p.duotone_pair();
    assert_eq!((dark, light), ([0x10, 0x10, 0x18], [0xf0, 0xf0, 0xf8]));
    let black_white =
        image::RgbImage::from_fn(2, 1, |x, _| image::Rgb([if x == 0 { 0 } else { 255 }; 3]));
    let png = genart::local::finish(&image::DynamicImage::ImageRgb8(black_white)).unwrap();
    let out = rgb(&duotone(&png, &p).unwrap());
    assert_eq!(out.get_pixel(0, 0).0[..3], dark);
    assert_eq!(out.get_pixel(1, 0).0[..3], light);
    let out = rgb(&remap(&png, &p).unwrap());
    assert_eq!(
        out.get_pixel(1, 0).0[..3],
        light,
        "remap tops out at the brightest token"
    );
}

#[test]
fn crop_fills_every_target_and_refuses_bad_sizes() {
    let src = grey_png();
    for t in [
        Target::Og,
        Target::Banner,
        Target::Icon,
        Target::Square,
        Target::Custom(90, 30),
    ] {
        let out = rgb(&crop::crop(&src, t).unwrap());
        assert_eq!(out.dimensions(), t.size(), "{t:?}");
    }
    for t in [Target::Custom(0, 10), Target::Custom(5000, 10)] {
        assert!(matches!(crop::crop(&src, t), Err(LocalError::Size { .. })));
    }
    let p = Palette::default();
    let e = background::background(Background::Mesh, 4097, 1, &p).unwrap_err();
    assert!(matches!(e, LocalError::Size { .. }), "{e}");
}

#[test]
fn inputs_are_typed_by_magic_and_tokens_must_be_hex() {
    let p = Palette::default();
    assert!(matches!(
        remap(b"<svg onload=x>", &p),
        Err(LocalError::Media(_))
    ));
    assert!(matches!(remap(b"", &p), Err(LocalError::Media(_))));
    let mut t = tokens("not-a-colour");
    t.insert("bg".into(), "#ABCDEF".into());
    let q = Palette::from_tokens(&t);
    assert_eq!(
        q.accent,
        Palette::default().accent,
        "malformed token keeps the default"
    );
    assert_eq!(palette::hex(q.bg), "#abcdef");
}
