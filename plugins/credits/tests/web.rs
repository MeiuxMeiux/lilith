//! W5-05b member routes: 401 signed out; `/me` applies today's free grant once across
//! reads; a member sees only their own balance, holds, entitlements and history; history
//! pages by cursor; limits follow the settings saved right now.

mod web_rig;

use lilith_plugin_credits::{Holder, Source};
use serde_json::json;
use web_rig::{spend, to_midnight, web, ALICE, BOB, NOW};

#[tokio::test]
async fn signed_out_is_401() {
    let w = web();
    for url in ["/me", "/me/history"] {
        assert_eq!(w.call("GET", url, None, false, None).await.0, 401, "{url}");
    }
}

#[tokio::test]
async fn daily_grant_once_and_only_own_rows() {
    let w = web();
    let bob = Holder::member(BOB).unwrap();
    w.lib
        .credits
        .admin_grant(&bob, "nocturne-admin", 40, None)
        .unwrap();
    w.lib
        .credits
        .entitle(&bob, "nocturne.hd", Source::Admin, None, "a")
        .unwrap();
    for _ in 0..2 {
        let (code, v) = w.call("GET", "/me", Some(ALICE), false, None).await;
        assert_eq!(code, 200);
        assert_eq!(
            (v["balance"].clone(), v["daily_free"].clone()),
            (json!(5), json!(5))
        );
        assert_eq!(v["member"], json!(ALICE));
        assert_eq!(v["entitlements"], json!([]), "not bob's");
    }
    let q = "SELECT COUNT(*) FROM credits_grants WHERE kind = 'daily_free'";
    assert_eq!(
        w.count(q),
        1,
        "one daily grant across two GETs (bob never read)"
    );
    let (_, h) = w.call("GET", "/me/history", Some(ALICE), false, None).await;
    assert_eq!(h["items"].as_array().unwrap().len(), 1);
    assert_eq!(h["items"][0]["what"], json!("daily_free"));
    assert_eq!(h["next"], json!(null));

    let (_, v) = w.call("GET", "/me", Some(BOB), false, None).await;
    assert_eq!(v["balance"], json!(45));
    assert_eq!(v["entitlements"][0]["feature"], json!("nocturne.hd"));
}

#[tokio::test]
async fn holds_history_pages_and_live_settings() {
    let w = web();
    let alice = Holder::member(ALICE).unwrap();
    w.lib
        .credits
        .admin_grant(&alice, "nocturne-admin", 20, None)
        .unwrap();
    let settled = w.lib.credits.reserve(&spend(&alice, 4)).unwrap();
    w.lib.credits.settle(settled.id).unwrap();
    let live = w.lib.credits.reserve(&spend(&alice, 3)).unwrap();

    let (_, v) = w.call("GET", "/me", Some(ALICE), false, None).await;
    assert_eq!(v["balance"], json!(18), "20 + 5 daily - 4 settled - 3 held");
    assert_eq!(v["holds"][0]["id"], json!(live.id.to_string()));
    assert_eq!(
        v["holds"].as_array().unwrap().len(),
        1,
        "settled is not live"
    );

    let mut seen = Vec::new();
    let mut url = "/me/history?limit=1".to_string();
    loop {
        let (code, p) = w.call("GET", &url, Some(ALICE), false, None).await;
        assert_eq!(code, 200);
        let items = p["items"].as_array().unwrap();
        seen.extend(items.iter().map(|i| format!("{}:{}", i["type"], i["what"])));
        let Some(next) = p["next"].as_str() else {
            break;
        };
        url = format!("/me/history?limit=1&before={next}");
    }
    seen.sort();
    assert_eq!(
        seen.len(),
        3,
        "admin + daily grants + one settled spend: {seen:?}"
    );
    assert!(seen.contains(&"\"spend\":\"nocturne.render\"".to_string()));
    for bad in ["limit=0", "limit=101", "before=x", "before=1_"] {
        let u = format!("/me/history?{bad}");
        assert_eq!(
            w.call("GET", &u, Some(ALICE), false, None).await.0,
            400,
            "{bad}"
        );
    }

    *w.fake.settings.lock().unwrap() = Some(r#"{"daily_member": 7}"#.into());
    w.lib.clock.advance(to_midnight(NOW));
    let (_, v) = w.call("GET", "/me", Some(ALICE), false, None).await;
    assert_eq!(v["daily_free"], json!(7), "settings read live");
}
