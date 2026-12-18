//! W7-05b `POST /new` caps and image refusals: every refusal stores nothing.
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod media;
mod web_kit;

use image::ImageFormat;
use web_kit::*;

fn png() -> Vec<u8> {
    media::bytes(&media::gradient(32, 24), ImageFormat::Png)
}

async fn refused(k: &Kit, parts: &[(String, Vec<u8>)]) -> (u16, String, String) {
    let (code, b) = k.post(parts, false).await;
    assert!(k.web.book().list(true).unwrap().is_empty(), "stored on {b}");
    let s = |x: &serde_json::Value| x.as_str().unwrap_or("").to_string();
    (code, s(&b["error"]), s(&b["field"]))
}

#[tokio::test]
async fn text_caps_kind_and_url_are_422_with_the_field() {
    let k = kit("web-caps", Fake::bot_ok());
    let long = "n".repeat(121);
    let got = refused(&k, &with(form("bug"), "title", long.as_bytes())).await;
    assert_eq!(got, (422, "too_long".into(), "title".into()));
    let got = refused(&k, &with(form("bug"), "body", "b".repeat(8001).as_bytes())).await;
    assert_eq!(got, (422, "too_long".into(), "body".into()));
    let got = refused(&k, &form("rant")).await;
    assert_eq!(got, (422, "bad_kind".into(), "kind".into()));
    let evil = b"https://elsewhere.example/x";
    let got = refused(&k, &with(form("bug"), "page_url", evil)).await;
    assert_eq!(got, (422, "bad_url".into(), "page_url".into()));
    let got = refused(&k, &with(form("bug"), "page_url", b"javascript:alert(1)")).await;
    assert_eq!(got.1, "bad_url");
    let got = refused(&k, &with(form("bug"), "title", &[0xff, 0xfe])).await;
    assert_eq!(got.1, "bad_text");
}

#[tokio::test]
async fn image_refusals_gif_garbage_too_many_and_too_large() {
    let k = kit("web-img", Fake::bot_ok());
    let gif = media::bytes(&media::gradient(8, 8), ImageFormat::Gif);
    let got = refused(&k, &with(form("bug"), "shot", &gif)).await;
    assert_eq!((got.0, got.1.as_str()), (422, "bad_image"));
    let got = refused(&k, &with(form("bug"), "shot", b"\x89PNG\r\n\x1a\nnope")).await;
    assert_eq!((got.0, got.1.as_str()), (422, "bad_image"));
    let mut four = form("bug");
    for _ in 0..4 {
        four = with(four, "shot", &png());
    }
    let got = refused(&k, &four).await;
    assert_eq!(got, (422, "too_many_shots".into(), "shot".into()));
    let mut big = png();
    big.resize(4 * 1024 * 1024 + 1, 0);
    let got = refused(&k, &with(form("bug"), "shot", &big)).await;
    assert_eq!(got, (413, "too_large".into(), "shot".into()));
}

#[tokio::test]
async fn three_shots_attach_and_an_empty_file_part_is_ignored() {
    let k = kit("web-shots", Fake::bot_ok());
    let mut f = with(form("bug"), "shot", b"");
    for fmt in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
        f = with(f, "shot", &media::bytes(&media::gradient(32, 24), fmt));
    }
    let (code, b) = k.post(&f, false).await;
    assert_eq!((code, b["number"].as_i64()), (201, Some(1)));
    let id = k.web.book().list(true).unwrap()[0].id.clone();
    let shots = k.web.book().attachments(&id).unwrap();
    assert_eq!(shots.len(), 3);
    assert!(shots.iter().all(|a| (a.width, a.height) == (32, 24)));
}

#[tokio::test]
async fn over_the_shared_quota_is_507_and_the_quota_counts_stored_bytes() {
    let k = kit_quota("web-quota", Fake::bot_ok(), 10);
    let (code, b) = k.post(&with(form("bug"), "shot", &png()), false).await;
    assert_eq!((code, b["error"].as_str()), (507, Some("over_quota")));
}
