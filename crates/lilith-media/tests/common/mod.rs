//! In-test fixtures (Nocturne): generated images, a JPEG carrying EXIF with GPS and an
//! orientation tag, and a PNG whose header claims a decompression-bomb size.
#![allow(dead_code)]

use image::{DynamicImage, ImageFormat, RgbImage};
use std::io::Cursor;

/// A `w` x `h` gradient.
pub fn gradient(w: u32, h: u32) -> DynamicImage {
    let img = RgbImage::from_fn(w, h, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8])
    });
    DynamicImage::ImageRgb8(img)
}

/// Encode `img` as `fmt` with image's own encoder.
pub fn bytes(img: &DynamicImage, fmt: ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    let img = match fmt {
        ImageFormat::Gif => DynamicImage::ImageRgba8(img.to_rgba8()),
        _ => img.clone(),
    };
    img.write_to(&mut out, fmt).expect("encode fixture");
    out.into_inner()
}

/// TIFF/EXIF body: IFD0 {Make "Nocturne", Orientation 6, GPS ptr}, GPS IFD {LatRef "N"}.
fn exif_tiff() -> Vec<u8> {
    let mut t = b"II*\0".to_vec();
    t.extend(8u32.to_le_bytes());
    let entry = |t: &mut Vec<u8>, tag: u16, typ: u16, n: u32, val: [u8; 4]| {
        t.extend(tag.to_le_bytes());
        t.extend(typ.to_le_bytes());
        t.extend(n.to_le_bytes());
        t.extend(val);
    };
    t.extend(3u16.to_le_bytes()); // IFD0 at 8, 42 bytes -> ends at 50
    entry(&mut t, 0x010F, 2, 9, 50u32.to_le_bytes());
    entry(&mut t, 0x0112, 3, 1, [6, 0, 0, 0]);
    entry(&mut t, 0x8825, 4, 1, 60u32.to_le_bytes());
    t.extend(0u32.to_le_bytes());
    t.extend(b"Nocturne\0\0"); // 50..60, padded
    t.extend(1u16.to_le_bytes()); // GPS IFD at 60
    entry(&mut t, 0x0001, 2, 2, *b"N\0\0\0");
    t.extend(0u32.to_le_bytes());
    t
}

/// A `w` x `h` JPEG with an APP1 EXIF segment (GPS + orientation 6) after SOI.
pub fn jpeg_with_exif(w: u32, h: u32) -> Vec<u8> {
    let plain = bytes(&gradient(w, h), ImageFormat::Jpeg);
    let mut payload = b"Exif\0\0".to_vec();
    payload.extend(exif_tiff());
    let len = u16::try_from(payload.len() + 2).expect("small");
    let mut out = plain[..2].to_vec();
    out.extend([0xFF, 0xE1]);
    out.extend(len.to_be_bytes());
    out.extend(payload);
    out.extend(&plain[2..]);
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for b in data {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = if c & 1 == 1 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// A valid tiny PNG whose IHDR claims `w` x `h` (CRC fixed up).
pub fn png_claiming(w: u32, h: u32) -> Vec<u8> {
    let mut p = bytes(&gradient(1, 1), ImageFormat::Png);
    p[16..20].copy_from_slice(&w.to_be_bytes());
    p[20..24].copy_from_slice(&h.to_be_bytes());
    let crc = crc32(&p[12..29]);
    p[29..33].copy_from_slice(&crc.to_be_bytes());
    p
}

/// Every regular file under `dir`, recursively.
pub fn files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).expect("read_dir").flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(files(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// EXIF block a decoder reports for `bytes` as `fmt`, if any.
pub fn exif_of(bytes: &[u8], fmt: ImageFormat) -> Option<Vec<u8>> {
    use image::ImageDecoder;
    let mut r = image::ImageReader::new(Cursor::new(bytes));
    r.set_format(fmt);
    r.into_decoder()
        .expect("decoder")
        .exif_metadata()
        .expect("exif")
}
