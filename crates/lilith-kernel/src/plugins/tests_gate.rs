//! BETA-PL-05: plugin routes deny by default. Unlisted route anonymous -> 401, non-GET
//! without CSRF -> 403, listed public routes pass, disabled stays 404, and a public
//! non-GET needs an anansi or signed entry or the manifest is refused.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::routing::get;
use axum::{Extension, Router};
use lilith_sdk::{Manifest, MigrationSrc, Plugin};
use tower::ServiceExt;

use super::Caller;
use crate::plugins::tests::load;

const HEAD: &str = "id = \"nocturne-gate\"\nname = \"Nocturne gate\"\nversion = \"0.1.0\"\n\
    api = \"1.0\"\nkind = \"feature\"\ncapabilities = [\"http:routes\"]\n";
const ROUTES: &str = "[routes]\npublic = [\"GET /open\", \"GET /item/{id}\", \"POST /form\", \
    \"POST /hook/{secret}\"]\nanansi = [\"POST /form\"]\nsigned = [\"POST /hook/{secret}\"]\n";

struct Gated;

impl Plugin for Gated {
    fn manifest(&self) -> &'static str {
        Box::leak(format!("{HEAD}{ROUTES}").into_boxed_str())
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        Vec::new()
    }
    fn routes(&self) -> Option<Router> {
        let ok = || async { "ok" };
        Some(
            Router::new()
                .route("/hello", get(ok).post(ok))
                .route("/open", get(ok).post(ok))
                .route("/item/{id}", get(ok))
                .route("/form", axum::routing::post(ok))
                .route("/hook/{secret}", axum::routing::post(ok)),
        )
    }
}

async fn call(r: &Router, m: Method, path: &str, who: Option<Caller>) -> StatusCode {
    let r = match who {
        Some(c) => r.clone().layer(Extension(c)),
        None => r.clone(),
    };
    let req = Request::builder().method(m).uri(path);
    let res = r.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    res.status()
}

fn rig() -> (super::super::Plugins, Router) {
    let (p, _) = load(vec![Arc::new(Gated)]).unwrap();
    let r = p.router();
    (p, r)
}

#[tokio::test]
async fn unlisted_route_needs_a_session_and_csrf() {
    let (p, r) = rig();
    p.enable("nocturne-gate").unwrap();
    let hello = "/p/nocturne-gate/hello";
    let (yes, no) = (Caller { csrf_ok: true }, Caller { csrf_ok: false });
    assert_eq!(
        call(&r, Method::GET, hello, None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&r, Method::POST, hello, None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(call(&r, Method::GET, hello, Some(no)).await, StatusCode::OK);
    assert_eq!(
        call(&r, Method::POST, hello, Some(no)).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&r, Method::POST, hello, Some(yes)).await,
        StatusCode::OK
    );
    // A public GET does not make the same path's POST public.
    let open = "/p/nocturne-gate/open";
    assert_eq!(
        call(&r, Method::POST, open, None).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn listed_public_routes_pass_anonymously() {
    let (p, r) = rig();
    p.enable("nocturne-gate").unwrap();
    for (m, path) in [
        (Method::GET, "/p/nocturne-gate/open"),
        (Method::HEAD, "/p/nocturne-gate/open"),
        (Method::GET, "/p/nocturne-gate/item/7"),
        (Method::POST, "/p/nocturne-gate/form"),
        (Method::POST, "/p/nocturne-gate/hook/s3cr3t"),
    ] {
        assert_eq!(
            call(&r, m.clone(), path, None).await,
            StatusCode::OK,
            "{m} {path}"
        );
    }
    p.disable("nocturne-gate").unwrap();
    let open = "/p/nocturne-gate/open";
    assert_eq!(
        call(&r, Method::GET, open, None).await,
        StatusCode::NOT_FOUND
    );
}

#[test]
fn public_non_get_needs_exactly_one_guard() {
    let parse = |routes: &str| Manifest::parse(&format!("{HEAD}{routes}")).map(|_| ());
    assert!(parse(ROUTES).is_ok());
    assert!(parse("").is_ok());
    // Parses (the SDK shape rule); the kernel then refuses load (tests_admit.rs).
    assert!(parse("[routes]\npublic = [\"DELETE /x\"]\nunguarded = [\"DELETE /x\"]\n").is_ok());
    for bad in [
        "[routes]\npublic = [\"POST /form\"]\n",
        "[routes]\npublic = [\"POST /f\"]\nanansi = [\"POST /f\"]\nsigned = [\"POST /f\"]\n",
        "[routes]\npublic = [\"GET /a\"]\nanansi = [\"GET /a\"]\n",
        "[routes]\nanansi = [\"POST /f\"]\n",
        "[routes]\npublic = [\"PUT /f\"]\nanansi = [\"PUT /f\"]\nunguarded = [\"PUT /f\"]\n",
        "[routes]\npublic = [\"GET /a\", \"GET /a\"]\n",
        "[routes]\npublic = [\"get /a\"]\n",
        "[routes]\npublic = [\"GET a\"]\n",
        "[routes]\npublic = [\"GET /../x\"]\n",
        "[routes]\npublic = [\"GET /a//b\"]\n",
        "[routes]\nprivate = [\"GET /a\"]\n",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_neighbouring_prefix_is_not_public() {
    let (m, _) = Manifest::parse(&format!("{HEAD}[routes]\npublic = [\"GET /\"]\n")).unwrap();
    let req = |p: &str| Request::get(p).body(Body::empty()).unwrap();
    assert_eq!(super::verdict(&m, &req("/p/nocturne-gate")), None);
    assert_eq!(super::verdict(&m, &req("/p/nocturne-gate/")), None);
    let other = super::verdict(&m, &req("/p/nocturne-gatex"));
    assert_eq!(other, Some(StatusCode::UNAUTHORIZED));
}
