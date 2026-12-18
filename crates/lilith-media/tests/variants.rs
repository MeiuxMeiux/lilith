//! Variants never upscale; originals keep their family, opaque variants are JPEG;
//! colour and placeholder.
use crate::common;
use common::*;
use image::{DynamicImage, ImageFormat, RgbImage};
use lilith_media::{dominant_hex, ingest, placeholder, plan_widths, Kind, Limits, Quota};
use lilith_media::{sniff, PLACEHOLDER_MAX};
use lilith_storage::{LocalStore, ObjectStore};

const OPEN: Quota = Quota {
    used: 0,
    limit: u64::MAX,
};

#[test]
fn widths_never_upscale() {
    assert_eq!(plan_widths(2000), vec![480, 960, 1600]);
    assert_eq!(plan_widths(1600), vec![480, 960]);
    assert_eq!(plan_widths(700), vec![480]);
    assert!(plan_widths(480).is_empty());
    assert!(plan_widths(10).is_empty());
}

#[test]
fn ingest_keeps_original_family_and_jpeg_variants_when_opaque() {
    let dir = tempfile::tempdir().expect("tmp");
    let store = LocalStore::new(dir.path()).expect("store");
    let l = Limits::default();
    let cases = [
        (ImageFormat::Png, 1700, Kind::Png, vec![480, 960, 1600]),
        (ImageFormat::WebP, 1000, Kind::Webp, vec![480, 960]),
        (ImageFormat::Gif, 300, Kind::Png, vec![]),
    ];
    for (fmt, w, want, widths) in cases {
        let src = bytes(&gradient(w, 100), fmt);
        let got = ingest(&store, &src, OPEN, &l).expect("ingest");
        assert_eq!(got.mime, want.mime(), "{fmt:?}");
        assert_eq!(got.original.mime, want.mime(), "{fmt:?}");
        assert_eq!((got.original.width, got.original.height), (w, 100));
        let vw: Vec<u32> = got.variants.iter().map(|v| v.width).collect();
        assert_eq!(vw, widths, "{fmt:?}");
        for v in &got.variants {
            assert!(v.width < got.original.width);
            assert_eq!(v.height, (100 * v.width / w).max(1));
            let data = store.get(&v.key).expect("get");
            assert_eq!(v.mime, Kind::Jpeg.mime(), "{fmt:?} opaque variant");
            assert_eq!(sniff(&data, &l).expect("typed"), Kind::Jpeg);
            assert_eq!(data.len() as u64, v.bytes);
        }
    }
}

#[test]
fn dominant_colour_and_placeholder() {
    let mut img = RgbImage::from_pixel(100, 50, image::Rgb([0x20, 0x30, 0x80]));
    for x in 0..20 {
        img.put_pixel(x, 0, image::Rgb([0xff, 0xff, 0xff]));
    }
    let img = DynamicImage::ImageRgb8(img);
    assert_eq!(dominant_hex(&img), "#203080");
    let ph = placeholder(&img).expect("placeholder");
    let back = image::load_from_memory_with_format(&ph, ImageFormat::Png).expect("png");
    assert_eq!(back.width().max(back.height()), PLACEHOLDER_MAX);
    assert!(ph.len() < 1024, "placeholder is {} bytes", ph.len());
}
