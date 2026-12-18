//! OH-32 published pages record their media uses: a page's cover and image blocks serve
//! on `/p/media` only while the page is visible; a draft-only use stays 404, and
//! unpublishing (or dropping the image) takes the bytes dark again. Rows are kept.
#![cfg(all(feature = "content", feature = "media"))]

mod pages_kit;
use crate::rig;
use pages_kit as kit;

use base64::Engine;
use kit::{go, on, page, public, save, status, URL};
use lilith_plugin_media::{src, Consent, Meta};
use serde_json::json;

/// A 1x1 PNG.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/// Media on, two library images uploaded; `(rig, owner, [cover, block])` ids.
fn with_media() -> (rig::Rig, rig::Who, [String; 2]) {
    let (r, owner) = on();
    let st = &r.booted.state;
    st.plugins.enable("media").unwrap();
    let lib = lilithd::wire::media::library(&st.store, &r.booted.loaded).unwrap();
    let png = base64::engine::general_purpose::STANDARD
        .decode(PNG)
        .unwrap();
    let up = |alt: &str| {
        let mut m = Meta::new(Consent::Ours);
        m.alt = alt.into();
        lib.upload(&png, &m, "nocturne-editor").unwrap()
    };
    let ids = [up("Nocturne moon"), up("Nocturne tide")];
    (r, owner, ids)
}

/// The original variant's public path for item `id` (what the cover's `src` names).
async fn orig(r: &rig::Rig, owner: &rig::Who, page_id: &str) -> String {
    let (code, v) = go(r, owner, "GET", &format!("{URL}/{page_id}/post"), None).await;
    assert_eq!(code, 200, "{v}");
    v["cover"]["src"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn published_cover_and_image_serve_drafts_do_not() {
    let (r, owner, [cover, img]) = with_media();
    let id = page(&r, &owner, "nocturne-moon").await;
    let pick = json!({"cover": {"media": cover, "alt": "Nocturne moon"}});
    let (code, v) = go(&r, &owner, "PUT", &format!("{URL}/{id}/post"), Some(pick)).await;
    assert_eq!(code, 200, "{v}");
    let block = json!([{"kind": "image", "src": src(&img, "orig.png"), "alt": "Nocturne tide"}]);
    let (code, v) = save(&r, &owner, &id, 0, block).await;
    assert_eq!(code, 200, "{v}");
    let (c_src, i_src) = (orig(&r, &owner, &id).await, src(&img, "orig.png"));

    assert_eq!(public(&r, &c_src).await.0, 404, "draft-only cover");
    assert_eq!(public(&r, &i_src).await.0, 404, "draft-only image");

    let (code, v) = status(&r, &owner, &id, "published").await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(public(&r, &c_src).await.0, 200, "published cover");
    assert_eq!(public(&r, &i_src).await.0, 200, "published image block");

    // A second page, never published, naming the same cover: no change for the first.
    let other = page(&r, &owner, "nocturne-draft").await;
    let pick = json!({"cover": {"media": cover, "alt": "Nocturne moon"}});
    let (code, _) = go(
        &r,
        &owner,
        "PUT",
        &format!("{URL}/{other}/post"),
        Some(pick),
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(public(&r, &c_src).await.0, 200, "still used by a live page");

    // Back to draft: dark again; the use rows stay (published = 0).
    let (code, _) = status(&r, &owner, &id, "draft").await;
    assert_eq!(code, 200);
    assert_eq!(public(&r, &c_src).await.0, 404, "unpublished cover");
    assert_eq!(public(&r, &i_src).await.0, 404, "unpublished image");
    let rows = "SELECT COUNT(*) FROM media_uses WHERE published = 0";
    assert_eq!(
        kit::count(&r, rows),
        3,
        "rows kept: page cover + image, draft cover"
    );
}

#[tokio::test]
async fn dropping_the_image_from_a_live_page_takes_it_dark() {
    let (r, owner, [_, img]) = with_media();
    let id = page(&r, &owner, "nocturne-tide").await;
    let i_src = src(&img, "orig.png");
    let block = json!([{"kind": "image", "src": i_src, "alt": "Nocturne tide"}]);
    assert_eq!(save(&r, &owner, &id, 0, block).await.0, 200);
    assert_eq!(status(&r, &owner, &id, "published").await.0, 200);
    assert_eq!(public(&r, &i_src).await.0, 200);
    assert_eq!(
        save(&r, &owner, &id, 1, json!([kit::para("Nocturne")]))
            .await
            .0,
        200
    );
    assert_eq!(public(&r, &i_src).await.0, 404, "no longer named");
}
