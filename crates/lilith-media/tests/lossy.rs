//! W4-02b: opaque variants are JPEG q82 (smaller, no metadata); real alpha stays lossless.
use crate::common;
use common::*;
use image::{DynamicImage, ImageFormat, RgbImage, RgbaImage};
use lilith_media::{encode, has_real_alpha, ingest, Ingested, Kind, Limits, Quota};
use lilith_storage::{LocalStore, ObjectStore};

const OPEN: Quota = Quota {
    used: 0,
    limit: u64::MAX,
};

/// Photo-like: smooth gradient plus deterministic sensor-style noise.
fn photo(w: u32, h: u32) -> RgbImage {
    let mut s = 0x2545_F491u32;
    RgbImage::from_fn(w, h, |x, y| {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        let n = (s % 24) as i32 - 12;
        let c = |v: u32| (v as i32 + n).clamp(0, 255) as u8;
        image::Rgb([c(x * 255 / w), c(y * 255 / h), c((x + y) * 128 / (w + h))])
    })
}

/// Same picture with one transparent pixel, or fully opaque RGBA.
fn rgba(w: u32, h: u32, hole: bool) -> DynamicImage {
    let mut img: RgbaImage = DynamicImage::ImageRgb8(photo(w, h)).to_rgba8();
    if hole {
        img.put_pixel(w / 2, h / 2, image::Rgba([0, 0, 0, 0]));
    }
    DynamicImage::ImageRgba8(img)
}

fn run(src: &[u8]) -> (tempfile::TempDir, LocalStore, Ingested) {
    let dir = tempfile::tempdir().expect("tmp");
    let store = LocalStore::new(dir.path()).expect("store");
    let got = ingest(&store, src, OPEN, &Limits::default()).expect("ingest");
    (dir, store, got)
}

fn variant_mimes(got: &Ingested) -> Vec<&'static str> {
    got.variants.iter().map(|v| v.mime).collect()
}

/// JPEG marker segments before SOS; panics if not a JPEG.
fn jpeg_markers(data: &[u8]) -> Vec<u8> {
    assert_eq!(&data[..2], &[0xFF, 0xD8], "SOI");
    let (mut i, mut out) = (2, Vec::new());
    while i + 4 <= data.len() && data[i] == 0xFF && data[i + 1] != 0xDA {
        out.push(data[i + 1]);
        i += 2 + usize::from(u16::from_be_bytes([data[i + 2], data[i + 3]]));
    }
    out
}

#[test]
fn opaque_png_photo_gets_smaller_jpeg_variants() {
    let img = DynamicImage::ImageRgb8(photo(1000, 600));
    let (_d, store, got) = run(&bytes(&img, ImageFormat::Png));
    assert_eq!(got.mime, "image/png");
    assert_eq!(got.original.mime, "image/png");
    assert_eq!(variant_mimes(&got), vec!["image/jpeg"; 2]);
    for v in &got.variants {
        let small = img.resize_exact(v.width, v.height, image::imageops::FilterType::Triangle);
        let png = encode(&small, Kind::Png).expect("png").len() as u64;
        assert!(v.bytes < png, "{}w jpeg {} >= png {png}", v.width, v.bytes);
        let data = store.get(&v.key).expect("get");
        let m = jpeg_markers(&data);
        assert!(!m.contains(&0xE1), "no APP1 (EXIF/XMP): {m:x?}");
        assert!(!m.contains(&0xE2), "no APP2 (ICC): {m:x?}");
        assert!(!data.windows(4).any(|w| w == b"Exif" || w == b"ICC_"));
    }
}

#[test]
fn png_with_one_transparent_pixel_keeps_png_variants() {
    let img = rgba(1000, 300, true);
    assert!(has_real_alpha(&img));
    assert!(
        !has_real_alpha(&rgba(10, 10, false)),
        "alpha channel alone is not alpha"
    );
    let (_d, _s, got) = run(&bytes(&img, ImageFormat::Png));
    assert_eq!(variant_mimes(&got), vec!["image/png"; 2]);
}

#[test]
fn opaque_rgba_png_still_gets_jpeg_variants() {
    let (_d, _s, got) = run(&bytes(&rgba(700, 200, false), ImageFormat::Png));
    assert_eq!(got.original.mime, "image/png");
    assert_eq!(variant_mimes(&got), vec!["image/jpeg"]);
}

#[test]
fn webp_opaque_to_jpeg_alpha_stays_webp() {
    let opaque = encode(&rgba(1000, 200, false), Kind::Webp).expect("webp");
    let (_d, _s, got) = run(&opaque);
    assert_eq!(got.original.mime, "image/webp");
    assert_eq!(variant_mimes(&got), vec!["image/jpeg"; 2]);
    let alpha = encode(&rgba(1000, 200, true), Kind::Webp).expect("webp");
    let (_d, _s, got) = run(&alpha);
    assert_eq!(got.original.mime, "image/webp");
    assert_eq!(variant_mimes(&got), vec!["image/webp"; 2]);
}

#[test]
fn quota_charges_real_stored_bytes() {
    let src = bytes(&DynamicImage::ImageRgb8(photo(1700, 400)), ImageFormat::Png);
    let (dir, store, got) = run(&src);
    let all: Vec<_> = std::iter::once(&got.original)
        .chain(&got.variants)
        .collect();
    let on_disk: u64 = files(dir.path())
        .iter()
        .map(|p| std::fs::metadata(p).expect("meta").len())
        .sum();
    let fetched: u64 = all
        .iter()
        .map(|s| store.get(&s.key).expect("get").len() as u64)
        .sum();
    assert_eq!(got.charged, on_disk);
    assert_eq!(got.charged, fetched);
    let tight = Quota {
        used: 0,
        limit: got.charged,
    };
    let dir2 = tempfile::tempdir().expect("tmp");
    let store2 = LocalStore::new(dir2.path()).expect("store");
    ingest(&store2, &src, tight, &Limits::default()).expect("exactly fits");
    let short = Quota {
        used: 1,
        limit: got.charged,
    };
    assert!(ingest(&store2, &src, short, &Limits::default()).is_err());
}
