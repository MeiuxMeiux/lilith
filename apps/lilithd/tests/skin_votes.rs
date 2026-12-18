//! DS-24: flavor feedback lands as admin to-dos; `?skin=` previews one response only and
//! only that response may be framed (by this origin).

use crate::rig;

use axum::body::Body;
use axum::http::Request;
use rig::{parse, rig, Rig};

async fn feedback(r: &Rig, body: &str, cookie: Option<&str>, same: bool) -> (u16, Option<String>) {
    let mut b = Request::builder()
        .method("POST")
        .uri("/skin/feedback")
        .header("content-type", "application/json");
    if same {
        b = b.header("sec-fetch-site", "same-origin");
    }
    if let Some(c) = cookie {
        b = b.header("cookie", c);
    }
    let (code, res, _) = r.send(b.body(Body::from(body.to_string())).unwrap()).await;
    let set = res
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().to_string());
    (code, set)
}

#[tokio::test]
async fn feedback_becomes_a_todo_until_marked_done() {
    let r = rig();
    let first = r#"{"skin":"paper","shortlist":true}"#;
    assert_eq!(
        feedback(&r, first, None, false).await.0,
        403,
        "cross-site refused"
    );
    let (code, set) = feedback(&r, first, None, true).await;
    assert_eq!(code, 200);
    let set = set.expect("visitor cookie minted");
    assert!(
        set.starts_with("li_fb=") && set.contains("HttpOnly"),
        "{set}"
    );
    let jar = set.split(';').next().unwrap().to_string();
    for bad in [r#"{"skin":"paper","rating":9}"#, r#"{"skin":"nope"}"#] {
        assert_eq!(feedback(&r, bad, Some(&jar), true).await.0, 400, "{bad}");
    }
    let rated = r#"{"skin":"paper","rating":4,"shortlist":true,"comment":"  love the type  "}"#;
    let (code, again) = feedback(&r, rated, Some(&jar), true).await;
    assert_eq!((code, again), (200, None), "known visitor keeps the cookie");

    let url = "/admin/api/skin/feedback";
    assert_ne!(r.call("GET", url, None, false, None).await.0, 200);
    let owner = r.step_up(&r.owner());
    let (code, _, body) = r.call("GET", url, Some(&owner), false, None).await;
    assert_eq!(code, 200, "{body}");
    let todos = parse(&body)["todos"].as_array().unwrap().clone();
    assert_eq!(todos.len(), 1, "one live row per visitor and skin: {body}");
    let t = &todos[0];
    assert_eq!(
        (t["skin"].as_str(), t["rating"].as_u64()),
        (Some("paper"), Some(4))
    );
    assert_eq!(t["comment"], "love the type");
    assert_eq!(
        (t["shortlist"].as_bool(), t["done"].as_bool()),
        (Some(true), Some(false))
    );

    let done = format!("{url}/{}/done", t["id"]);
    assert_eq!(r.call("POST", &done, Some(&owner), true, None).await.0, 200);
    assert_eq!(
        r.call("POST", &format!("{url}/999/done"), Some(&owner), true, None)
            .await
            .0,
        404
    );
    let (_, _, body) = r.call("GET", url, Some(&owner), false, None).await;
    assert_eq!(parse(&body)["todos"][0]["done"], true);
    // The island's CSRF source: the session's token signed in, "" signed out.
    let (_, _, body) = r
        .call("GET", "/skin/feedback", Some(&owner), false, None)
        .await;
    assert!(!parse(&body)["csrf"].as_str().unwrap().is_empty());
    let (_, _, body) = r.call("GET", "/skin/feedback", None, false, None).await;
    assert_eq!(parse(&body)["csrf"], "");
}

#[cfg(feature = "content")]
fn page(r: &Rig) {
    use lilith_plugin_content::{Kind, Revisions, Tree};
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = std::sync::Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let id = tree.create(None, Kind::Page, "look", "Look").unwrap().id;
    let b = [serde_json::json!({"kind": "heading", "level": 2, "text": "Look"})];
    Revisions::new(store, clock).save(&id, &b, "owner").unwrap();
    tree.publish(&id).unwrap();
}

#[cfg(feature = "content")]
#[tokio::test]
async fn a_skin_query_previews_and_only_then_allows_self_framing() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    page(&r);
    let (_, res, html) = r
        .call("GET", "/look?skin=paper&mode=light", None, false, None)
        .await;
    assert!(
        html.contains("data-skin=\"paper\" data-theme=\"light\""),
        "{html}"
    );
    let csp = res.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(csp.contains("frame-ancestors 'self'"), "{csp}");
    assert!(
        res.headers().get("set-cookie").is_none(),
        "a preview stores nothing"
    );
    let (_, res, html) = r.call("GET", "/look?skin=nope", None, false, None).await;
    assert!(!html.contains("data-skin=\"nope\""));
    let csp = res.headers()["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("frame-ancestors 'none'"), "{csp}");
}
