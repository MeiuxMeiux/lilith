//! sniff types by magic only; caps and decode limits refuse bombs before allocation.
use crate::common;
use common::*;
use image::ImageFormat;
use lilith_media::{decode, sniff, Kind, Limits, MediaError};

#[test]
fn types_by_magic_bytes() {
    let l = Limits::default();
    let img = gradient(8, 8);
    let cases = [
        (ImageFormat::Jpeg, Kind::Jpeg),
        (ImageFormat::Png, Kind::Png),
        (ImageFormat::Gif, Kind::Gif),
        (ImageFormat::WebP, Kind::Webp),
    ];
    for (fmt, kind) in cases {
        assert_eq!(
            sniff(&bytes(&img, fmt), &l).expect("typed"),
            kind,
            "{fmt:?}"
        );
    }
}

#[test]
fn unknown_empty_and_oversize_are_typed_errors() {
    let l = Limits::default();
    // Text that a file name would call "nocturne.jpg" is still not an image.
    let text = b"Nocturne cover art, honest";
    assert!(matches!(sniff(text, &l), Err(MediaError::Unknown)));
    assert!(matches!(
        sniff(b"RIFF\0\0\0\0WAVE", &l),
        Err(MediaError::Unknown)
    ));
    assert!(matches!(sniff(b"", &l), Err(MediaError::Empty)));
    let small = Limits {
        max_bytes: 10,
        ..Limits::default()
    };
    let png = bytes(&gradient(8, 8), ImageFormat::Png);
    assert!(matches!(
        sniff(&png, &small),
        Err(MediaError::TooLarge { cap: 10, .. })
    ));
}

#[test]
fn bomb_header_is_refused_before_decoding() {
    let bomb = png_claiming(30_000, 30_000);
    assert_eq!(bomb.len(), bytes(&gradient(1, 1), ImageFormat::Png).len());
    match decode(&bomb, &Limits::default()) {
        Err(MediaError::TooManyPixels { width, height, .. }) => {
            assert_eq!((width, height), (30_000, 30_000));
        }
        other => panic!("bomb not refused: {other:?}"),
    }
    // One side over the whole pixel budget trips image's own width limit.
    let wide = png_claiming(50_000_000, 1);
    assert!(matches!(
        decode(&wide, &Limits::default()),
        Err(MediaError::DecodeLimit(_) | MediaError::TooManyPixels { .. })
    ));
}

#[test]
fn allocation_cap_is_enforced() {
    let png = bytes(&gradient(200, 200), ImageFormat::Png);
    let tight = Limits {
        max_alloc: 1024,
        ..Limits::default()
    };
    let r = decode(&png, &tight);
    assert!(matches!(r, Err(MediaError::DecodeLimit(_))), "{r:?}");
    assert!(decode(&png, &Limits::default()).is_ok());
}
