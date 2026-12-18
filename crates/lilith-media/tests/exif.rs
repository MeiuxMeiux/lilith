//! Re-encode drops all metadata: a JPEG with EXIF/GPS comes out with none, upright.
use crate::common;
use common::*;
use image::ImageFormat;
use lilith_media::{decode, encode, ingest, ingest_decoded, Kind, Limits, Quota};
use lilith_storage::{LocalStore, ObjectStore};

#[test]
fn fixture_really_carries_exif_and_gps() {
    let src = jpeg_with_exif(40, 20);
    let exif = exif_of(&src, ImageFormat::Jpeg).expect("fixture has exif");
    assert!(exif.windows(8).any(|w| w == b"Nocturne"));
    assert!(exif.windows(2).any(|w| w == 0x8825u16.to_le_bytes()));
}

#[test]
fn reencoded_jpeg_has_no_exif_and_is_upright() {
    let src = jpeg_with_exif(40, 20);
    let d = decode(&src, &Limits::default()).expect("decode");
    assert_eq!(d.kind, Kind::Jpeg);
    // Orientation 6 (rotate 90) was applied before the metadata was dropped.
    assert_eq!((d.image.width(), d.image.height()), (20, 40));
    let out = encode(&d.image, d.kind).expect("encode");
    assert_eq!(exif_of(&out, ImageFormat::Jpeg), None);
    assert!(!out.windows(4).any(|w| w == b"Exif"));
    assert!(!out.windows(8).any(|w| w == b"Nocturne"));
}

#[test]
fn ingested_objects_carry_no_exif() {
    let dir = tempfile::tempdir().expect("tmp");
    let store = LocalStore::new(dir.path()).expect("store");
    let src = jpeg_with_exif(600, 500);
    let quota = Quota {
        used: 0,
        limit: u64::MAX,
    };
    let got = ingest(&store, &src, quota, &Limits::default()).expect("ingest");
    assert_eq!(got.variants.len(), 1, "500 wide upright: only w480");
    for s in std::iter::once(&got.original).chain(&got.variants) {
        let data = store.get(&s.key).expect("get");
        assert_eq!(exif_of(&data, ImageFormat::Jpeg), None, "{}", s.key);
        assert!(!data.windows(8).any(|w| w == b"Nocturne"));
    }
}

#[test]
fn ingest_decoded_matches_ingest_and_drops_exif() {
    let dir = tempfile::tempdir().expect("tmp");
    let store = LocalStore::new(dir.path()).expect("store");
    let src = jpeg_with_exif(600, 500);
    let q = Quota {
        used: 0,
        limit: u64::MAX,
    };
    let once = decode(&src, &Limits::default()).expect("decode");
    let a = ingest_decoded(&store, &once, q).expect("ingest_decoded");
    let b = ingest(&store, &src, q, &Limits::default()).expect("ingest");
    assert_eq!(
        a, b,
        "same objects whether decoded by the caller or by ingest"
    );
    let data = store.get(&a.original.key).expect("get");
    assert_eq!(exif_of(&data, ImageFormat::Jpeg), None);
}
