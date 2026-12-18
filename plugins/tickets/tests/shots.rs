//! SEC-T1 + T7: screenshot pixel cap from the header (before any decode), the decode
//! gate (busy = 503 + Retry-After, nothing stored), shots still typed and EXIF-free
//! through the route, and an own-path page_url filed end to end.
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod media;
mod web_kit;

use std::time::{Duration, Instant};

use image::ImageFormat;
use lilith_media::MediaError;
use lilith_plugin_tickets::book::decode_shot;
use lilith_plugin_tickets::check::SHOT_MAX_PIXELS;
use lilith_plugin_tickets::web::Gate;
use lilith_plugin_tickets::Error;
use lilith_storage::{LocalStore, ObjectKey, ObjectStore};
use web_kit::*;

fn png() -> Vec<u8> {
    media::bytes(&media::gradient(32, 24), ImageFormat::Png)
}

#[test]
fn a_40_mp_header_is_refused_before_any_decode() {
    // A tiny valid PNG whose IHDR claims 8000x5000 (40 MP: the media default allows it).
    let bomb = media::png_claiming(8000, 5000);
    let t = Instant::now();
    let got = decode_shot(&bomb);
    // TooManyPixels only comes from the header check; a full decode of a 1x1 body
    // claiming 40 MP would fail as Decode instead.
    assert!(
        matches!(got, Err(Error::Media(MediaError::TooManyPixels { cap, .. })) if cap == SHOT_MAX_PIXELS),
        "{got:?}"
    );
    assert!(t.elapsed() < Duration::from_millis(50), "{:?}", t.elapsed());
    let over = decode_shot(&media::png_claiming(4001, 4000));
    assert!(matches!(
        over,
        Err(Error::Media(MediaError::TooManyPixels { .. }))
    ));
    let at = decode_shot(&media::png_claiming(4000, 4000));
    assert!(
        matches!(at, Err(Error::Media(MediaError::Decode(_)))),
        "16 MP passes the header"
    );
}

#[tokio::test]
async fn the_route_answers_too_big_pixels_and_stores_nothing() {
    let k = kit("shots-px", Fake::bot_ok());
    let bomb = media::png_claiming(8000, 5000);
    let (code, b) = k.post(&with(form("bug"), "shot", &bomb), false).await;
    assert_eq!((code, b["error"].as_str()), (422, Some("too_big_pixels")));
    assert!(k.web.book().list(true).unwrap().is_empty());
}

#[tokio::test]
async fn a_full_gate_is_503_busy_with_retry_after_and_frees_after() {
    let gate = Gate::new(1, Duration::from_millis(30));
    let k = kit_gate("shots-gate", Fake::bot_ok(), gate.clone());
    let held = gate.enter().await.expect("the one permit");
    let (code, head, b) = k.send(k.request(&with(form("bug"), "shot", &png()))).await;
    assert_eq!((code, b["error"].as_str()), (503, Some("busy")));
    assert_eq!(
        head.get("retry-after").and_then(|v| v.to_str().ok()),
        Some("5")
    );
    assert!(
        k.web.book().list(true).unwrap().is_empty(),
        "busy stores nothing"
    );
    let (code, _) = k.post(&form("bug"), false).await;
    assert_eq!(code, 201, "a report without shots needs no decode permit");
    drop(held);
    let (code, _) = k.post(&with(form("bug"), "shot", &png()), false).await;
    assert_eq!(code, 201);
    assert_eq!(
        gate.free(),
        1,
        "the permit is returned after the blocking job"
    );
}

#[tokio::test]
async fn posts_beyond_the_permits_wait_at_the_gate_then_pass() {
    let gate = Gate::new(2, Duration::from_secs(5));
    let k = kit_gate("shots-par", Fake::bot_ok(), gate.clone());
    let (a, b) = (gate.enter().await.unwrap(), gate.enter().await.unwrap());
    let posts: Vec<_> = (0..3)
        .map(|_| k.post_task(with(form("bug"), "shot", &png())))
        .collect();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        posts.iter().all(|p| !p.is_finished()),
        "all wait while the gate is full"
    );
    assert!(k.web.book().list(true).unwrap().is_empty());
    drop(a);
    let mut codes = Vec::new();
    for p in posts {
        codes.push(p.await.unwrap());
    }
    assert_eq!(codes, [201, 201, 201], "one permit serves them in turn");
    assert_eq!(
        gate.free(),
        1,
        "b is still held; every post returned its permit"
    );
    drop(b);
}

#[tokio::test]
async fn shots_through_the_route_are_typed_and_exif_free() {
    let k = kit("shots-exif", Fake::bot_ok());
    let src = media::jpeg_with_exif(40, 20);
    let (code, _) = k.post(&with(form("bug"), "shot", &src), false).await;
    assert_eq!(code, 201);
    let id = k.web.book().list(true).unwrap()[0].id.clone();
    let a = &k.web.book().attachments(&id).unwrap()[0];
    assert_eq!((a.mime.as_str(), a.width, a.height), ("image/jpeg", 20, 40));
    let objects = LocalStore::new(k.dir.path()).unwrap();
    let data = objects
        .get(&ObjectKey::parse(&a.media_key).unwrap())
        .unwrap();
    assert_eq!(media::exif_of(&data, ImageFormat::Jpeg), None);
    assert!(!data.windows(8).any(|w| w == b"Nocturne"));
}

#[tokio::test]
async fn own_path_page_url_files_and_foreign_is_refused() {
    let k = kit("shots-url", Fake::bot_ok());
    let (code, _) = k
        .post(&with(form("bug"), "page_url", b"/docs/a?x=1"), false)
        .await;
    assert_eq!(code, 201);
    let id = k.web.book().list(true).unwrap()[0].id.clone();
    let t = k.web.book().get(&id).unwrap();
    assert_eq!(
        t.page_url.as_deref(),
        Some("https://nocturne.example/docs/a?x=1")
    );
    for bad in [
        &b"//elsewhere.example/x"[..],
        b"https://elsewhere.example/x",
    ] {
        let (code, b) = k.post(&with(form("bug"), "page_url", bad), false).await;
        assert_eq!((code, b["error"].as_str()), (422, Some("bad_url")));
    }
}
