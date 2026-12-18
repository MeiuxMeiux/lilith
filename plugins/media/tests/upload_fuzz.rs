//! Upload fuzz (security pass 3): seeded mutations of real image bytes, polyglots and
//! hostile SVG. Upload never panics; what it accepts is typed by content into the
//! allowlist (an SVG polyglot is sanitized or refused); a refusal writes no item.
use crate::common;
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod img;

use image::ImageFormat;
use lilith_plugin_media::{Consent, Meta};

const ALLOWED: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/webp",
    "image/gif",
    "image/avif",
    "image/svg+xml",
    "audio/mpeg",
    "audio/wav",
    "audio/ogg",
    "audio/flac",
    "audio/mp4",
    "application/pdf",
];

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn seeds() -> Vec<Vec<u8>> {
    let g = img::gradient(24, 16);
    vec![
        img::bytes(&g, ImageFormat::Png),
        img::bytes(&g, ImageFormat::Jpeg),
        b"%PDF-1.7\n%Nocturne\n".to_vec(),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"4\" height=\"4\"/></svg>"
            .to_vec(),
        b"\x89PNG\r\n\x1a\n<svg onload=alert(1)><script>x</script></svg>".to_vec(),
        b"<!DOCTYPE html><svg><script>alert(1)</script></svg>".to_vec(),
        b"GIF89a<html><script>alert(1)</script>".to_vec(),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"><a href=\"javascript:x\"/></svg>".to_vec(),
    ]
}

fn mutate(r: &mut Rng, b: &[u8]) -> Vec<u8> {
    let mut v = b.to_vec();
    match r.below(4) {
        0 => v.truncate(r.below(v.len() + 1)),
        1 => (0..1 + r.below(8)).for_each(|_| {
            let i = r.below(v.len());
            if let Some(x) = v.get_mut(i) {
                *x = r.next() as u8;
            }
        }),
        2 => v.extend((0..r.below(64)).map(|_| r.next() as u8)),
        _ => v = (0..r.below(256)).map(|_| r.next() as u8).collect(),
    }
    v
}

#[test]
fn hostile_uploads_never_panic_and_only_allowlisted_types_land() {
    let (lib, _d) = common::library("up_fuzz");
    let mut r = Rng(0x5eed_d537);
    let mut stored = 0;
    for (i, seed) in seeds().iter().enumerate() {
        for n in 0..60 {
            let bytes = if n == 0 {
                seed.clone()
            } else {
                mutate(&mut r, seed)
            };
            let Ok(id) = lib.upload(&bytes, &Meta::new(Consent::Ours), "admin-nyx") else {
                continue;
            };
            stored += 1;
            let item = lib.get(&id).unwrap();
            assert!(
                ALLOWED.contains(&item.mime.as_str()),
                "seed {i}/{n}: {}",
                item.mime
            );
        }
    }
    assert_eq!(lib.list().unwrap().len(), stored, "a refusal wrote an item");
    assert!(stored > 0, "the clean seeds must land");
}
