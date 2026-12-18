//! OH-29: the first-run list's `facts` step stays open while the content settings hold
//! facts in `unconfirmed`, and its hint names them; none held back = done; content off =
//! the step is skipped.
#![cfg(feature = "content")]

use crate::rig;

use serde_json::{json, Value};

const URL: &str = "/admin/api/onboarding";
const STEPS: &str = r#"
[[steps]]
id = "facts"
label = "Confirm your facts"
hint = "Check what the site says."
panel = "content"
"#;

async fn steps(r: &rig::Rig, who: &rig::Who) -> Value {
    let (code, _, text) = r.call("GET", URL, Some(who), true, None).await;
    assert_eq!(code, 200, "{text}");
    serde_json::from_str::<Value>(&text).unwrap()["steps"].clone()
}

async fn put(r: &rig::Rig, who: &rig::Who, url: &str, body: &str) {
    assert_eq!(r.call("PUT", url, Some(who), true, Some(body)).await.0, 200);
}

#[tokio::test]
async fn facts_step_lists_unconfirmed_until_none_are_left() {
    let r = rig::rig();
    let owner = r.step_up(&r.owner());
    let dir = r.dir.path().join("site/settings/onboarding");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("steps.toml"), STEPS).unwrap();
    assert_eq!(steps(&r, &owner).await, json!([]), "content off = skipped");

    put(
        &r,
        &owner,
        "/admin/api/plugins/content",
        "{\"enabled\":true}",
    )
    .await;
    let s = steps(&r, &owner).await;
    assert_eq!(s[0]["done"], true, "nothing held back: {s}");
    assert_eq!(s[0]["hint"], "Check what the site says.");

    let url = "/admin/api/plugins/content/settings";
    let list = [
        "contact.phone",
        "identity.owner_name",
        "socials.apple_music",
        "socials.tiktok",
        "socials.youtube",
        "socials.x",
        "footer.legal",
        "seo.description",
        "contact.email",
        "contact.location",
        "identity.tagline",
        "identity.what_is",
    ];
    let body = json!({"settings": {"unconfirmed": list}}).to_string();
    put(&r, &owner, url, &body).await;
    let s = steps(&r, &owner).await;
    assert_eq!(s[0]["done"], false, "{s}");
    let hint = s[0]["hint"].as_str().unwrap();
    assert!(
        hint.starts_with("Check what the site says. Unconfirmed: contact phone, identity owner name, socials apple music, socials tiktok,"),
        "{hint}"
    );
    assert!(hint.ends_with(", +4 more."), "first 8 then a count: {hint}");

    put(
        &r,
        &owner,
        url,
        &json!({"settings": {"unconfirmed": []}}).to_string(),
    )
    .await;
    let s = steps(&r, &owner).await;
    assert_eq!(
        (s[0]["done"].clone(), s[0]["hint"].clone()),
        (json!(true), json!("Check what the site says."))
    );
}
