//! Routes over a fake host: public current text; member sign/attest (guardian only);
//! staff verify (`waivers.verify`); admin docs and versions (`waivers.manage`).

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::web::{call, Fake};
use lilith_plugin_waivers::WaiversPlugin;
use lilith_sdk::Plugin;

#[tokio::test]
async fn the_route_table_enforces_who_may_do_what() {
    let r = common::rig();
    let app = WaiversPlugin::new(r.w.clone(), Arc::new(Fake))
        .routes()
        .unwrap();
    let doc = r#"{"slug":"night-run","title":"Nocturne night run"}"#;
    assert_eq!(
        call(&app, "POST", "/api/docs", "ada", doc).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, "POST", "/api/docs", "admin", doc).await.0,
        StatusCode::OK
    );
    let v = r#"{"body_md":"Nocturne run release","valid_days":365}"#;
    assert_eq!(
        call(&app, "POST", "/api/docs/night-run/versions", "ada", v)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, "POST", "/api/docs/night-run/versions", "admin", v)
            .await
            .1["n"],
        1
    );
    let (code, cur) = call(&app, "GET", "/api/docs/night-run", "", "").await;
    assert_eq!((code, cur["n"].as_i64()), (StatusCode::OK, Some(1)));
    let sign =
        r#"{"n":1,"dependent":"ada:kit","typed_name":"Ada Nocturne","sig_path":"M 1 1 L 50 50"}"#;
    assert_eq!(
        call(&app, "POST", "/api/docs/night-run/sign", "", sign)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&app, "POST", "/api/docs/night-run/sign", "bo", sign)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (code, s) = call(&app, "POST", "/api/docs/night-run/sign", "ada", sign).await;
    assert_eq!(code, StatusCode::OK, "{s}");
    let id = s["id"].as_str().unwrap().to_string();
    let (_, ok) = call(
        &app,
        "GET",
        "/api/valid?dependent=ada:kit&doc=night-run",
        "ada",
        "",
    )
    .await;
    assert_eq!(ok["valid"], true);
    let pdf = format!("/api/signatures/{id}/pdf");
    assert_eq!(
        call(&app, "GET", &pdf, "bo", "").await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(call(&app, "GET", &pdf, "admin", "").await.0, StatusCode::OK);
    let at = r#"{"dependent":"ada:kit","kind":"partner-pass","value":"NOC-77"}"#;
    let (_, a) = call(&app, "POST", "/api/attest", "ada", at).await;
    let ver = format!("/api/attestations/{}/verify", a["id"].as_str().unwrap());
    assert_eq!(
        call(&app, "POST", &ver, "ada", "").await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, "POST", &ver, "staff", "").await.0,
        StatusCode::OK
    );
    let rv = format!("/api/signatures/{id}/revoke");
    assert_eq!(
        call(&app, "POST", &rv, "bo", r#"{"reason":"x"}"#).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, "POST", &rv, "ada", r#"{"reason":"redo"}"#)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(&app, "GET", "/api/chain", "admin", "").await.1["ok"],
        true
    );
}
