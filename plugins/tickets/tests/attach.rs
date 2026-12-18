//! Attachments: PNG/JPEG/WebP only (by magic), 4 MB cap, 3 per ticket, EXIF gone.
use crate::common;
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod media;

use common::*;
use image::ImageFormat;
use lilith_media::MediaError;
use lilith_plugin_tickets::Error;
use lilith_storage::{LocalStore, ObjectStore};

const Q: u64 = u64::MAX;

fn png() -> Vec<u8> {
    media::bytes(&media::gradient(32, 24), ImageFormat::Png)
}

#[test]
fn png_jpeg_webp_attach_and_a_fourth_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let objects = LocalStore::new(dir.path()).unwrap();
    let b = book("attach-ok");
    let id = b.create(&new_ticket()).unwrap().id;
    for fmt in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
        let bytes = media::bytes(&media::gradient(32, 24), fmt);
        let a = b.attach(&objects, &id, "member-ada", &bytes, Q).unwrap();
        assert_eq!((a.width, a.height), (32, 24));
        assert!(a.media_key.starts_with("media/sha256/"));
    }
    assert!(matches!(
        b.attach(&objects, &id, "member-ada", &png(), Q),
        Err(Error::TooManyAttachments { max: 3 })
    ));
    assert_eq!(b.reporter_view(&id, &ada()).unwrap().attachments.len(), 3);
    let n = b
        .events(&id)
        .unwrap()
        .iter()
        .filter(|e| e.kind == "attach")
        .count();
    assert_eq!(n, 3);
}

#[test]
fn non_image_svg_gif_and_oversize_refused() {
    let dir = tempfile::tempdir().unwrap();
    let objects = LocalStore::new(dir.path()).unwrap();
    let b = book("attach-bad");
    let id = b.create(&new_ticket()).unwrap().id;
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>x</script></svg>"#;
    for bytes in [&b"plain text, Nocturne"[..], &svg[..]] {
        assert!(matches!(
            b.attach(&objects, &id, "a", bytes, Q),
            Err(Error::Media(MediaError::Unknown))
        ));
    }
    let gif = media::bytes(&media::gradient(8, 8), ImageFormat::Gif);
    assert!(matches!(
        b.attach(&objects, &id, "a", &gif, Q),
        Err(Error::BadType(_))
    ));
    let mut big = png();
    big.resize(5 * 1024 * 1024, 0);
    assert!(matches!(
        b.attach(&objects, &id, "a", &big, Q),
        Err(Error::Media(MediaError::TooLarge { .. }))
    ));
    assert!(b.attachments(&id).unwrap().is_empty());
    assert_eq!(
        std::fs::read_dir(dir.path()).unwrap().count(),
        0,
        "nothing stored"
    );
}

#[test]
fn exif_is_stripped_via_media_ingest() {
    let dir = tempfile::tempdir().unwrap();
    let objects = LocalStore::new(dir.path()).unwrap();
    let b = book("attach-exif");
    let id = b.create(&new_ticket()).unwrap().id;
    let src = media::jpeg_with_exif(40, 20);
    assert!(media::exif_of(&src, ImageFormat::Jpeg).is_some());
    let a = b.attach(&objects, &id, "member-ada", &src, Q).unwrap();
    assert_eq!((a.width, a.height), (20, 40), "orientation applied");
    let key = lilith_storage::ObjectKey::parse(&a.media_key).unwrap();
    let data = objects.get(&key).unwrap();
    assert_eq!(media::exif_of(&data, ImageFormat::Jpeg), None);
    assert!(!data.windows(8).any(|w| w == b"Nocturne"));
}
