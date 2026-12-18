//! DS-61 roadmap voting gates: anonymous 401, no CSRF 403, the per-member rate limit,
//! publishing is roadmap.manage, and roadmap off answers 404 roadmap_off.
#![cfg(feature = "roadmap")]

mod roadmap_kit;

use roadmap_kit::{call, setup, user, vote_url};

#[tokio::test]
async fn anonymous_csrf_and_rate_limit() {
    let (r, owner, open, shut) = setup();
    let bo = user(&r, &owner, "member", "Nocturne Bo");
    let (code, _) = call(&r, "POST", &vote_url(&open), None, None).await;
    assert_eq!(code, 401, "no anonymous votes");
    let (code, _, _) = r
        .call("POST", &vote_url(&open), Some(&bo), false, None)
        .await;
    assert_eq!(code, 403, "CSRF required");
    let (code, _) = call(&r, "GET", "/admin/api/roadmap/items", None, None).await;
    assert_eq!(code, 401);

    lilithd::wire::roadmap::board(&r.booted.state.store)
        .set_voting(true)
        .unwrap();
    for _ in 0..10 {
        assert_eq!(
            call(&r, "POST", &vote_url(&open), Some(&bo), None).await.0,
            200
        );
    }
    let (code, v) = call(&r, "POST", &vote_url(&open), Some(&bo), None).await;
    assert_eq!((code, v["error"].as_str()), (429, Some("rate_limited")));

    let url = format!("/admin/api/roadmap/items/{shut}/public");
    assert_eq!(
        call(&r, "PUT", &url, Some(&bo), Some(r#"{"public":true}"#))
            .await
            .0,
        403
    );
    let (code, v) = call(&r, "PUT", &url, Some(&owner), Some(r#"{"public":true}"#)).await;
    assert_eq!((code, v["public"].as_bool()), (200, Some(true)), "{v}");
    let page = lilithd::wire::roadmap::board(&r.booted.state.store)
        .page()
        .unwrap();
    assert!(
        page.contains("Nocturne staff notes"),
        "published item reaches the public board"
    );
}

#[tokio::test]
async fn roadmap_off_is_404() {
    let (r, owner, open, _) = setup();
    let _ = r.booted.state.plugins.disable("roadmap");
    let (code, v) = call(&r, "POST", &vote_url(&open), Some(&owner), None).await;
    assert_eq!((code, v["error"].as_str()), (404, Some("roadmap_off")));
}
