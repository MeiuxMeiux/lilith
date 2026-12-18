//! NIGHT-LILITH-01: the confirm link needs a button. GET only reads (scanners and
//! prefetch never opt anyone in), POST confirms once and is idempotent, a dead token
//! is 410 on both verbs, and the page has no native control beyond one button, no
//! inline style or script, and never echoes the token.

use crate::common;

use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use common::{block_on, Fx, MemSealer, NOW};
use lilith_sdk::Plugin;
use mail::lists::{self, confirm_page, Lists, Source, Subscribed, OPTIN_TTL_MS};
use tower::ServiceExt;

type Fixture = (&'static Fx, String, axum::Router);

fn fixture(now: i64) -> Fixture {
    named(now, None)
}

/// One pending subscriber; the routes run at `now` (with the host's product name).
fn named(now: i64, product: Option<&str>) -> Fixture {
    let s: &'static MemSealer = Box::leak(Box::new(MemSealer::new()));
    let fx: &'static Fx = Box::leak(Box::new(Fx::new()));
    let l = Lists::new(s);
    l.ensure_list(&fx.ctx(), "news", "Nocturne news", NOW)
        .unwrap();
    let r = l.subscribe(
        &fx.ctx(),
        "news",
        "reader@nocturne.example",
        (Source::Form, None),
        NOW,
    );
    let Subscribed::Pending { token, .. } = r.unwrap() else {
        panic!("pending")
    };
    let app = mail::Mail::default()
        .with_product(product.unwrap_or(""))
        .with_lists(move |c| lists::handle(&Lists::new(s), &fx.ctx(), &c, now))
        .routes()
        .unwrap();
    (fx, token, app)
}

fn call(app: &axum::Router, m: Method, path: &str) -> (StatusCode, String, [String; 2]) {
    let req = Request::builder().method(m).uri(path).body(Body::empty());
    let res = block_on(app.clone().oneshot(req.unwrap())).unwrap();
    let h = |n: &str| {
        let v = res.headers().get(n).map(|v| v.to_str().unwrap().to_owned());
        v.unwrap_or_default()
    };
    let hs = [h("cache-control"), h("referrer-policy")];
    let code = res.status();
    let body = block_on(to_bytes(res.into_body(), 1 << 16)).unwrap();
    (code, String::from_utf8(body.to_vec()).unwrap(), hs)
}

fn status(fx: &Fx) -> String {
    let q = "SELECT status FROM mail_subscriptions";
    fx.store.read(|c| c.all::<(String,)>(q, [])).unwrap()[0]
        .0
        .clone()
}

#[test]
fn get_does_not_confirm() {
    let (fx, token, app) = fixture(NOW + 1);
    let path = format!("/lists/confirm/{token}");
    for _ in 0..3 {
        let (code, body, hs) = call(&app, Method::GET, &path);
        assert_eq!(code, StatusCode::OK);
        assert_eq!(body.matches("<form").count(), 1, "{body}");
        assert!(body.contains("method=\"post\"") && body.contains("<button"));
        assert_eq!(hs, ["no-store".to_string(), "no-referrer".into()]);
    }
    assert_eq!(status(fx), "pending", "a GET never opts in");
}

#[test]
fn post_confirms_once_and_repeats_the_same_page() {
    let (fx, token, app) = fixture(NOW + 1);
    let path = format!("/lists/confirm/{token}");
    let (code, first, hs) = call(&app, Method::POST, &path);
    assert_eq!(code, StatusCode::OK, "{first}");
    assert!(first.contains(confirm_page::DONE));
    assert_eq!(hs, ["no-store".to_string(), "no-referrer".into()]);
    assert_eq!(status(fx), "confirmed");
    let (code, again, _) = call(&app, Method::POST, &path);
    assert_eq!((code, again), (StatusCode::OK, first), "idempotent");
    let n = "SELECT count(*) FROM mail_consent WHERE action = 'confirm'";
    let rows = fx.store.read(|c| c.all::<(i64,)>(n, [])).unwrap()[0].0;
    assert!(rows <= 1, "confirmed once, {rows} consent rows");
}

#[test]
fn dead_token_is_410_on_both_verbs_and_not_consumed() {
    let (_, _, app) = fixture(NOW + 1);
    let bad = format!("/lists/confirm/{}", "ab".repeat(32));
    for m in [Method::GET, Method::POST] {
        let (code, body, hs) = call(&app, m, &bad);
        assert_eq!(code, StatusCode::GONE);
        assert!(body.contains(confirm_page::GONE));
        assert_eq!(hs[0], "no-store");
    }
    let (fx, token, late) = fixture(NOW + OPTIN_TTL_MS + 1);
    let path = format!("/lists/confirm/{token}");
    assert_eq!(call(&late, Method::GET, &path).0, StatusCode::GONE);
    assert_eq!(call(&late, Method::POST, &path).0, StatusCode::GONE);
    assert_eq!(status(fx), "pending", "an expired link changes nothing");
}

#[test]
fn page_has_one_button_no_inline_style_no_token() {
    let (_, token, app) = fixture(NOW + 1);
    let (_, body, _) = call(&app, Method::GET, &format!("/lists/confirm/{token}"));
    for bad in [
        "<script", "style=", "<style", "<select", "<input", "checkbox", "radio",
    ] {
        assert!(!body.contains(bad), "{bad} in {body}");
    }
    assert!(!body.contains(&token), "token echoed");
    assert!(body.contains("noindex"));
    let unwired = mail::Mail::default().routes().unwrap();
    let path = format!("/lists/confirm/{token}");
    assert_eq!(call(&unwired, Method::GET, &path).0, StatusCode::NOT_FOUND);
}

#[test]
fn pages_name_the_product_and_link_home() {
    let (_, token, app) = named(NOW + 1, Some(" Nocturne <night> "));
    let path = format!("/lists/confirm/{token}");
    let (_, ask, _) = call(&app, Method::GET, &path);
    let (_, done, _) = call(&app, Method::POST, &path);
    for body in [&ask, &done] {
        let title = "<title>Confirm: Nocturne &lt;night&gt;</title>";
        assert!(body.contains(title), "{body}");
        let home = "<a href=\"/\">Back to Nocturne &lt;night&gt;</a>";
        assert!(body.contains(home) && !body.contains("<night>"), "{body}");
        assert!(body.contains("<html lang=\"en\">") && body.contains("width=device-width"));
        assert!(body.contains("<link rel=\"stylesheet\" href=\"/assets/skin.css\">"));
    }
    let (_, token, app) = fixture(NOW + 1);
    let (_, plain, _) = call(&app, Method::GET, &format!("/lists/confirm/{token}"));
    assert!(plain.contains(">Back to the home page</a>"), "{plain}");
}
