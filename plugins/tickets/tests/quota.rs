//! SEC-T3: the shared screenshot quota covers originals AND width variants, is checked
//! before the ticket exists, in the same write: a 507 leaves no ticket and no object.
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod media;
mod web_kit;

use image::ImageFormat;
use web_kit::*;

/// Wide enough for two width variants (480, 960).
fn wide() -> Vec<u8> {
    media::bytes(&media::gradient(1200, 300), ImageFormat::Png)
}

/// Every file under the kit's media dir.
fn objects(k: &Kit) -> usize {
    fn walk(p: &std::path::Path) -> usize {
        std::fs::read_dir(p).map_or(0, |d| {
            d.flatten()
                .map(|e| match e.file_type() {
                    Ok(t) if t.is_dir() => walk(&e.path()),
                    _ => 1,
                })
                .sum()
        })
    }
    walk(k.dir.path())
}

#[tokio::test]
async fn variants_are_charged_and_counted() {
    let k = kit("quota-variants", Fake::bot_ok());
    let (code, _) = k.post(&with(form("bug"), "shot", &wide()), false).await;
    assert_eq!(code, 201);
    let id = k.web.book().list(true).unwrap()[0].id.clone();
    let originals: i64 = k.web.book().attachments(&id).unwrap()[0].bytes;
    let used = k.web.book().quota_used().unwrap();
    assert!(
        used > originals as u64,
        "variants count: {used} vs {originals}"
    );
    assert_eq!(objects(&k), 3, "original + two variants");
}

#[tokio::test]
async fn over_quota_leaves_zero_tickets_and_zero_objects() {
    // Room for one full shot (with variants), not for three.
    let probe = kit("quota-probe", Fake::bot_ok());
    probe.post(&with(form("bug"), "shot", &wide()), false).await;
    let one = probe.web.book().quota_used().unwrap();
    let k = kit_quota("quota-507", Fake::bot_ok(), one * 2);
    let mut three = form("bug");
    for _ in 0..3 {
        three = with(three, "shot", &wide());
    }
    let (code, b) = k.post(&three, false).await;
    assert_eq!((code, b["error"].as_str()), (507, Some("over_quota")));
    assert!(k.web.book().list(true).unwrap().is_empty(), "no ticket");
    assert_eq!(objects(&k), 0, "no object");
    // Charged per attachment: two single-shot reports fit, the third does not.
    for _ in 0..2 {
        let (code, _) = k.post(&with(form("bug"), "shot", &wide()), false).await;
        assert_eq!(code, 201);
    }
    let (code, _) = k.post(&with(form("bug"), "shot", &wide()), false).await;
    assert_eq!(code, 507, "used is read from the stored rows");
    assert_eq!(k.web.book().list(true).unwrap().len(), 2);
}
