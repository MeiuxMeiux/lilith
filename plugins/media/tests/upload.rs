//! Uploads: typed by content, capped per kind, EXIF gone, variants never upscale, and
//! the portrait rule refused (in code and by the table).
use crate::common;
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod img;

use image::ImageFormat;
use lilith_plugin_media::{Caps, Consent, Error, Meta};

fn ours() -> Meta {
    Meta::new(Consent::Ours)
}

#[test]
fn typed_by_content_not_name() {
    let (lib, _d) = common::library("up_type");
    let png = img::bytes(&img::gradient(64, 32), ImageFormat::Png);
    let id = lib.upload(&png, &ours(), "admin-nyx").unwrap();
    let item = lib.get(&id).unwrap();
    assert_eq!(
        (item.kind.as_str(), item.mime.as_str()),
        ("image", "image/png")
    );
    let err = lib
        .upload(b"MZ\x90\x00 not an image", &ours(), "admin-nyx")
        .unwrap_err();
    assert!(matches!(err, Error::Unknown), "{err:?}");
    let pdf = lib
        .upload(b"%PDF-1.7\n%Nocturne set list\n", &ours(), "admin-nyx")
        .unwrap();
    assert_eq!(lib.get(&pdf).unwrap().kind, "file");
    assert!(lib.list().unwrap().len() == 2);
}

#[test]
fn size_cap_refuses_before_writing() {
    let (lib, dir) = common::library("up_cap");
    let mut caps = Caps::default();
    caps.image.max_bytes = 100;
    let lib = lib.with_caps(caps);
    let png = img::bytes(&img::gradient(64, 64), ImageFormat::Png);
    assert!(png.len() > 100);
    let err = lib.upload(&png, &ours(), "admin-nyx").unwrap_err();
    assert!(matches!(err, Error::TooLarge { cap: 100, .. }), "{err:?}");
    assert!(img::files(dir.path()).is_empty(), "nothing stored");
    assert!(lib.list().unwrap().is_empty());
}

#[test]
fn exif_is_gone_from_every_object() {
    let (lib, dir) = common::library("up_exif");
    let src = img::jpeg_with_exif(40, 20);
    let id = lib.upload(&src, &ours(), "admin-nyx").unwrap();
    let files = img::files(dir.path());
    assert!(!files.is_empty());
    for f in files {
        let b = std::fs::read(&f).unwrap();
        assert!(!b.windows(4).any(|w| w == b"Exif"), "{f:?}");
        assert!(!b.windows(8).any(|w| w == b"Nocturne"), "{f:?}");
    }
    // Orientation applied before the metadata was dropped.
    let item = lib.get(&id).unwrap();
    assert_eq!((item.width, item.height), (20, 40));
}

#[test]
fn variants_are_390_768_1440_and_never_upscale() {
    let (lib, _d) = common::library("up_var");
    let png = img::bytes(&img::gradient(1000, 500), ImageFormat::Png);
    let id = lib.upload(&png, &ours(), "admin-nyx").unwrap();
    let vs = lib.variants(&id).unwrap();
    assert!(vs[0].name.starts_with("orig."));
    let widths: Vec<u32> = vs
        .iter()
        .filter(|v| !v.name.starts_with("orig"))
        .map(|v| v.width)
        .collect();
    assert!(widths.contains(&390) && widths.contains(&768), "{widths:?}");
    assert!(widths.iter().all(|w| *w < 1000), "no upscale: {widths:?}");
    assert!(
        vs.iter().any(|v| v.name == "768.jpg"),
        "fallback for an opaque image"
    );
}

#[test]
fn generated_with_a_person_is_refused() {
    let (lib, _d) = common::library("up_portrait");
    let png = img::bytes(&img::gradient(16, 16), ImageFormat::Png);
    let mut m = Meta::new(Consent::Generated);
    m.has_person = true;
    let err = lib.upload(&png, &m, "admin-nyx").unwrap_err();
    assert!(matches!(err, Error::Refused(_)), "{err:?}");
    // An existing generated item cannot be flipped to has_person either.
    let id = lib
        .upload(&png, &Meta::new(Consent::Generated), "admin-nyx")
        .unwrap();
    assert!(matches!(lib.set_meta(&id, &m), Err(Error::Refused(_))));
    // And the table refuses it even past the code check.
    let db = common::store("up_portrait_sql");
    let r = db.write(|c| {
        c.execute(
            "INSERT INTO media_items (id, kind, mime, sha256, bytes, consent, has_person, \
             created_by, created_at, updated_at) VALUES ('x', 'image', 'image/png', 's', 1, \
             'generated', 1, 'a', 0, 0)",
            [],
        )
    });
    assert!(r.is_err());
}
