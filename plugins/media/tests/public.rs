//! The public route serves only items a published owner uses, immutable; staff routes
//! need a session, CSRF on writes, and the right permission.
use crate::common;
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod img;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use image::ImageFormat;
use lilith_plugin_media::{id_of, routes, src, Consent, Meta};
use tower::ServiceExt;

async fn call(
    app: &axum::Router,
    req: Request<Body>,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let r = app.clone().oneshot(req).await.unwrap();
    let (p, b) = r.into_parts();
    (
        p.status,
        p.headers,
        to_bytes(b, 1 << 24).await.unwrap().to_vec(),
    )
}

fn get(path: &str) -> Request<Body> {
    Request::get(path).body(Body::empty()).unwrap()
}

#[tokio::test(flavor = "current_thread")]
async fn unpublished_is_404_published_is_immutable() {
    let (lib, _d) = common::library("pub_route");
    let png = img::bytes(&img::gradient(800, 400), ImageFormat::Png);
    let id = lib
        .upload(&png, &Meta::new(Consent::Ours), "admin-nyx")
        .unwrap();
    let app = routes::router(lib.clone(), common::staff());
    let path = format!("/{id}/768.jpg");
    assert_eq!(
        call(&app, get(&path)).await.0,
        StatusCode::NOT_FOUND,
        "no use yet"
    );
    lib.set_uses(
        "content:page:nocturne-home",
        std::slice::from_ref(&id),
        false,
    )
    .unwrap();
    assert_eq!(
        call(&app, get(&path)).await.0,
        StatusCode::NOT_FOUND,
        "draft use"
    );
    lib.set_uses(
        "content:page:nocturne-home",
        std::slice::from_ref(&id),
        true,
    )
    .unwrap();
    let (st, head, body) = call(&app, get(&path)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(head["content-type"], "image/jpeg");
    assert!(head["cache-control"]
        .to_str()
        .unwrap()
        .contains("immutable"));
    assert_eq!(head["x-content-type-options"], "nosniff");
    assert!(body.starts_with(&[0xFF, 0xD8, 0xFF]));
    assert_eq!(
        call(&app, get(&format!("/{id}/9999.jpg"))).await.0,
        StatusCode::NOT_FOUND
    );
    // The page drops the image: it goes dark again (row kept, unpublished).
    lib.set_uses("content:page:nocturne-home", &[], true)
        .unwrap();
    assert_eq!(call(&app, get(&path)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        lib.uses(&id).unwrap(),
        vec![("content:page:nocturne-home".into(), false)]
    );
}

#[tokio::test(flavor = "current_thread")]
async fn staff_routes_check_session_csrf_and_perm() {
    let (lib, _d) = common::library("pub_staff");
    let app = routes::router(lib.clone(), common::staff());
    assert_eq!(call(&app, get("/items")).await.0, StatusCode::UNAUTHORIZED);
    let as_ = |who: &str, csrf: bool, path: &str, body: Vec<u8>| {
        let mut r = Request::post(path).header("x-who", who);
        if csrf {
            r = r.header("x-csrf", "ok");
        }
        r.body(Body::from(body)).unwrap()
    };
    let png = img::bytes(&img::gradient(32, 32), ImageFormat::Png);
    let up = "/upload?consent=ours&alt=Nocturne%20moon";
    assert_eq!(
        call(&app, as_("editor-luna", false, up, png.clone()))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, as_("stranger", true, up, png.clone())).await.0,
        StatusCode::FORBIDDEN
    );
    let (st, _, body) = call(&app, as_("editor-luna", true, up, png.clone())).await;
    assert_eq!(st, StatusCode::CREATED);
    let id = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(lib.get(&id).unwrap().meta.alt, "Nocturne moon");
    let bad = "/upload?consent=generated&has_person=true";
    assert_eq!(
        call(&app, as_("admin-nyx", true, bad, png)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    // An image block can name the item: `src` round-trips through `id_of`.
    assert_eq!(id_of(&src(&id, "768.jpg")), Some(id.as_str()));
    assert_eq!(id_of(&format!("media:{id}")), Some(id.as_str()));
    assert_eq!(id_of("/p/media/../etc/passwd"), None);
}
