//! DS-95 show/hide: a hidden coin keeps its row and history but the public show answers
//! 404; the admin overview still lists it (with the settings the panel round-trips:
//! provider, key id and slug, the token NAME) and `shown` defaults to true.

use crate::common;

use axum::http::StatusCode;
use common::fake::{app, call};
use lilith_plugin_coin::routes::MANAGE;
use lilith_plugin_coin::Coin;

#[tokio::test(flavor = "current_thread")]
async fn hidden_coin_is_404_in_public_and_listed_in_admin() {
    let r = common::rig("coin_shown");
    let mut c = common::coin("brass", &format!("https://{}", common::HOST));
    c.shown = false;
    r.svc.put("owner", &c).unwrap();
    assert!(!r.svc.get("brass").unwrap().shown, "stored hidden");
    let app = app(r.svc.clone(), r.egress);
    let (code, body) = call(&app, "/show/brass", &[], "").await;
    assert_eq!(code, StatusCode::NOT_FOUND, "{body}");
    let (code, body) = call(&app, "/admin", &[("x-who", "m1"), ("x-perms", MANAGE)], "").await;
    assert_eq!(code, StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    let row = &v["coins"][0];
    assert_eq!(row["shown"], false, "{body}");
    assert_eq!(
        (row["key_id"].as_i64(), row["key_slug"].as_str()),
        (Some(7), Some("noct"))
    );
    assert_eq!(row["token"], "coin_token", "the vault name only");
    // The admin row parses back into a Coin (the panel saves it unchanged but `shown`).
    let mut back: Coin = serde_json::from_value(row.clone()).unwrap();
    back.shown = true;
    r.svc.put("owner", &back).unwrap();
    assert_eq!(call(&app, "/show/brass", &[], "").await.0, StatusCode::OK);
}

#[test]
fn shown_defaults_to_true() {
    let j = r#"{"slug":"brass","label":"Nocturne","provider":"https://coins.nocturne.example","key_id":7,"key_slug":"noct","destination":"https://nocturne.example/listen"}"#;
    assert!(serde_json::from_str::<Coin>(j).unwrap().shown);
}
