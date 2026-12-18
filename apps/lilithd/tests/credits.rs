//! W5-05b: the credits plugin mounts at /p/credits behind the kernel gate. Signed out is
//! 401; a member sees only their own balance and history, with today's free grant
//! applied once across reads; the saved settings are read live; disabled, every route
//! is a 404 and every row is kept; re-enabled, the same balance is back.
#![cfg(feature = "credits")]

use crate::rig;

use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use rig::{parse, rig, Rig, Who};
use serde_json::json;

fn member(r: &Rig, owner: &Who, name: &str, role: &str) -> Who {
    let st = &r.booted.state;
    let user = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, name, role)
    })
    .unwrap();
    r.who(user)
}

fn count(r: &Rig, q: &str) -> i64 {
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
}

#[tokio::test]
async fn own_rows_daily_once_live_settings_and_disable_keeps_rows() {
    let r = rig();
    let owner = r.owner();
    let ada = member(&r, &owner, "Nocturne Ada", "member");
    let bo = member(&r, &owner, "Nocturne Bo", "member");
    let p = &r.booted.state.plugins;
    p.enable("credits").unwrap();

    for url in ["/p/credits/me", "/p/credits/me/history"] {
        assert_eq!(r.call("GET", url, None, false, None).await.0, 401, "{url}");
    }
    for _ in 0..2 {
        let (code, res, text) = r
            .call("GET", "/p/credits/me", Some(&ada), false, None)
            .await;
        assert_eq!(code, 200, "{text}");
        assert_eq!(res.headers()["cache-control"], "no-store");
        let v = parse(&text);
        assert_eq!(
            (v["balance"].clone(), v["daily_free"].clone()),
            (json!(10), json!(10))
        );
        assert_eq!(v["member"], json!(ada.user.to_string()));
    }
    let daily = "SELECT COUNT(*) FROM credits_grants WHERE kind = 'daily_free'";
    assert_eq!(
        count(&r, daily),
        1,
        "one grant across two GETs; bo has none yet"
    );
    let (_, _, text) = r
        .call("GET", "/p/credits/me/history", Some(&ada), false, None)
        .await;
    assert_eq!(parse(&text)["items"].as_array().unwrap().len(), 1);

    // Owner lowers bo's daily grant through the settings panel; the route reads it live.
    let s = json!({ "settings": { "daily_member": 2 } }).to_string();
    let url = "/admin/api/plugins/credits/settings";
    let (code, _, text) = r.call("PUT", url, Some(&owner), true, Some(&s)).await;
    assert_eq!(code, 200, "{text}");
    let (_, _, text) = r.call("GET", "/p/credits/me", Some(&bo), false, None).await;
    assert_eq!(parse(&text)["balance"], json!(2));
    let (_, _, text) = r
        .call("GET", "/p/credits/me/history", Some(&bo), false, None)
        .await;
    assert_eq!(
        parse(&text)["items"][0]["units"],
        json!(2),
        "only bo's own grant"
    );

    let rows = "SELECT COUNT(*) FROM credits_grants";
    let before = count(&r, rows);
    p.disable("credits").unwrap();
    for url in ["/p/credits/me", "/p/credits/me/history", "/p/credits/ping"] {
        assert_eq!(
            r.call("GET", url, Some(&ada), false, None).await.0,
            404,
            "{url}"
        );
    }
    assert_eq!(count(&r, rows), before, "disable never deletes");
    p.enable("credits").unwrap();
    let (_, _, text) = r
        .call("GET", "/p/credits/me", Some(&ada), false, None)
        .await;
    assert_eq!(
        parse(&text)["balance"],
        json!(10),
        "same balance after re-enable"
    );
}
