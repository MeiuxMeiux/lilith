//! OH-30: publishing (or scheduling) a page that still holds a `{{fill:...}}`
//! placeholder is a 409 `unfilled` refusal, not a 500; the page stays a draft.
#![cfg(feature = "content")]

mod pages_kit;
use crate::rig;
use pages_kit as kit;

use kit::{on, page, para, public, save, status};
use serde_json::json;

#[tokio::test]
async fn publishing_an_unfilled_page_is_a_409() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    save(&r, &owner, &id, 0, json!([para("Nocturne: {{fill:bio}}")])).await;
    let (code, v) = status(&r, &owner, &id, "published").await;
    assert_eq!(code, 409, "{v}");
    assert_eq!(v["error"], "unfilled", "{v}");
    assert_eq!(public(&r, "/about").await.0, 404, "still a draft");
}
