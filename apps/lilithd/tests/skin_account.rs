//! W3-07b/d: a signed-in user's cookie choice merges into the account (only when no row
//! exists; a stored row wins), persists across sessions, and is ignored when user_choice is off; settings writes are
//! owner/admin + CSRF, checked, and stored as revisions.
#![cfg(feature = "content")]

use crate::rig;
mod skin_page;

use rig::{parse, rig};
use skin_page::{get, head, settings, site_on};

#[tokio::test]
async fn cookie_choice_merges_into_the_account_at_sign_in() {
    let r = rig();
    let owner = site_on(&r).await;
    let both = format!("{}; li_skin=velvet.light", owner.cookie());
    let (_, html, _) = get(&r, "/", &both).await;
    assert!(head(&html)
        .0
        .contains("data-skin=\"velvet\" data-theme=\"light\""));
    // No cookie now: the account remembers the merged choice.
    let (_, html, _) = get(&r, "/", &owner.cookie()).await;
    assert!(head(&html)
        .0
        .contains("data-skin=\"velvet\" data-theme=\"light\""));
    let (code, _, text) = r
        .call("GET", "/skin/choice", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200);
    assert_eq!(parse(&text)["choice"]["skin"], "velvet");
    // A stored choice beats a later cookie; a signed-in PUT needs CSRF.
    let (_, html, _) = get(&r, "/", &format!("{}; li_skin=paper.dark", owner.cookie())).await;
    assert!(head(&html).0.contains("data-skin=\"velvet\""));
    let body = Some(r#"{"skin":"paper","mode":"dark"}"#);
    assert_eq!(
        r.call("PUT", "/skin/choice", Some(&owner), false, body)
            .await
            .0,
        403
    );
    assert_eq!(
        r.call("PUT", "/skin/choice", Some(&owner), true, body)
            .await
            .0,
        200
    );
    let (_, html, _) = get(&r, "/", &owner.cookie()).await;
    assert!(head(&html)
        .0
        .contains("data-skin=\"paper\" data-theme=\"dark\""));
    // A new session (sign in again elsewhere) wears the stored choice, cookie-less.
    let again = r.who(owner.user);
    let (_, html, _) = get(&r, "/", &again.cookie()).await;
    assert!(head(&html)
        .0
        .contains("data-skin=\"paper\" data-theme=\"dark\""));
    // user_choice off: the stored choice and the cookie are both ignored.
    let off = r#"{"default":{"pack":"nocturne"},"mode_default":"light","user_choice":"off"}"#;
    assert_eq!(settings(&r, &owner, off).await, 200);
    let both = format!("{}; li_skin=velvet.dark", again.cookie());
    let (_, html, _) = get(&r, "/", &both).await;
    let tag = head(&html).0;
    assert!(
        tag.contains("data-skin=\"nocturne\" data-theme=\"light\""),
        "{tag}"
    );
}

#[tokio::test]
async fn settings_are_owner_admin_csrf_and_checked() {
    let r = rig();
    let owner = site_on(&r).await;
    let editor = r.editor(&owner);
    let ok = r#"{"default":{"pack":"nocturne"},"mode_default":"light","user_choice":"on"}"#;
    assert_eq!(settings(&r, &editor, ok).await, 403);
    let url = "/admin/api/skin/settings";
    assert_eq!(
        r.call("PUT", url, Some(&owner), false, Some(ok)).await.0,
        403
    );
    let bad_pack = r#"{"default":{"pack":"nope"},"mode_default":"dark","user_choice":"on"}"#;
    assert_eq!(settings(&r, &owner, bad_pack).await, 400);
    let bad_seed =
        r##"{"default":{"seeds":["#zzzzzz","#101010"]},"mode_default":"dark","user_choice":"on"}"##;
    assert_eq!(settings(&r, &owner, bad_seed).await, 400);
    assert_eq!(settings(&r, &owner, ok).await, 200);
    assert_eq!(settings(&r, &owner, ok).await, 200, "a second revision");
    let (code, _, text) = r.call("GET", url, Some(&owner), false, None).await;
    let v = parse(&text);
    assert_eq!((code, v["rev"].as_i64()), (200, Some(2)));
    assert_eq!(v["settings"]["default"]["pack"], "nocturne");
    assert!(v["packs"].as_array().unwrap().len() >= 7);
    let (_, html, _) = get(&r, "/", "").await;
    assert!(head(&html)
        .0
        .contains("data-skin=\"nocturne\" data-theme=\"light\""));
}
