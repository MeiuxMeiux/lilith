//! REL-18 client portal home: `GET /admin/api/account/portal` lists the enabled plugins'
//! `[[portal]]` entries the caller may open, each perm read live (role matrix); a stranger
//! gets 401; a disabled plugin offers nothing; `GET /account` is a site page wearing the
//! chrome, mounting the `portal-home` island with the portal sheet.
#![cfg(all(feature = "content", feature = "roadmap"))]

use crate::rig;

use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use rig::{parse, rig, Rig, Who};

const API: &str = "/admin/api/account/portal";

/// (status, entry ids as `plugin/id`) for `who`.
async fn entries(r: &Rig, who: Option<&Who>) -> (u16, Vec<String>) {
    let (code, _, body) = r.call("GET", API, who, false, None).await;
    let v = parse(&body);
    let ids = v["entries"].as_array().cloned().unwrap_or_default();
    let ids = ids.iter().map(|e| {
        format!(
            "{}/{}",
            e["plugin"].as_str().unwrap(),
            e["id"].as_str().unwrap()
        )
    });
    (code, ids.collect())
}

fn user(r: &Rig, owner: &Who, role: &str) -> Who {
    let st = &r.booted.state;
    let u = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, "Nocturne Guest", role)
    });
    r.who(u.unwrap())
}

fn on(r: &Rig, ids: &[&str]) {
    for id in ids {
        r.booted.state.plugins.enable(id).unwrap();
    }
}

#[tokio::test]
async fn role_matrix_is_read_live() {
    let r = rig();
    on(&r, &["content", "roadmap"]);
    let owner = r.owner();
    assert_eq!(entries(&r, None).await.0, 401, "stranger");
    let member = user(&r, &owner, "member");
    let (code, ids) = entries(&r, Some(&member)).await;
    assert_eq!(
        (code, ids.contains(&"roadmap/ideas".to_string())),
        (200, true)
    );
    // A role without roadmap.vote does not see the gated entry, until it is granted (live).
    let st = &r.booted.state;
    rbac::in_tx(&st.store, |c| {
        rbac::create_role(c, &ChainHook, owner.user, "guest", &[])
    })
    .unwrap();
    let guest = user(&r, &owner, "guest");
    let (code, ids) = entries(&r, Some(&guest)).await;
    assert_eq!(
        (code, ids.contains(&"roadmap/ideas".to_string())),
        (200, false)
    );
    let vote = "roadmap.vote";
    rbac::in_tx(&st.store, |c| {
        rbac::grant_perm(c, &ChainHook, owner.user, "guest", vote)
    })
    .unwrap();
    assert!(entries(&r, Some(&guest))
        .await
        .1
        .contains(&"roadmap/ideas".to_string()));
}

#[tokio::test]
async fn disabled_plugin_offers_nothing() {
    let r = rig();
    on(&r, &["content", "roadmap"]);
    let owner = r.owner();
    let member = user(&r, &owner, "member");
    assert!(entries(&r, Some(&member))
        .await
        .1
        .contains(&"roadmap/ideas".to_string()));
    r.booted.state.plugins.disable("roadmap").unwrap();
    let (code, ids) = entries(&r, Some(&member)).await;
    assert_eq!(code, 200);
    assert!(!ids.iter().any(|i| i.starts_with("roadmap/")), "{ids:?}");
}

#[tokio::test]
async fn account_page_wears_the_site_and_mounts_the_island() {
    let r = rig();
    on(&r, &["content"]);
    let (code, res, html) = r.call("GET", "/account", None, false, None).await;
    assert_eq!(code, 200);
    let ct = res.headers()["content-type"].to_str().unwrap();
    assert!(ct.starts_with("text/html"), "{ct}");
    assert!(html.contains("data-island=\"portal-home\""), "{html}");
    assert!(html.contains("<title>Your account"), "title");
    assert!(html.contains("/assets/portal."), "portal sheet linked");
    assert!(html.contains("type=\"module\""), "island loader");
    assert!(
        !html.contains("<select") && !html.contains("style=\""),
        "li-* only, no inline style"
    );
}
