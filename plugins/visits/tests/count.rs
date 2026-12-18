//! The count hook end to end: the layer around a tiny app, the channel, the worker step.
//! Staff, preview and curtained requests never count; a full queue drops; GPC/DNT only
//! moves the anonymous total; uniques start over at UTC midnight.

use crate::common;

use std::sync::mpsc::Receiver;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request};
use axum::middleware::from_fn_with_state;
use axum::response::Html;
use axum::routing::get;
use axum::Router;
use common::{browser, rig, Eyes, Rig, DAY, NOON};
use lilith_plugin_visits::counter::step;
use lilith_plugin_visits::uniques::Uniques;
use lilith_plugin_visits::{layer, Counter, Hit, Hook};
use serde_json::Value;
use tower::ServiceExt;

fn app(on: bool) -> (Router, Receiver<Hit>) {
    let (counter, rx) = Counter::channel(64);
    let hook = Hook {
        counter,
        watch: Arc::new(Eyes(on)),
    };
    let r = Router::new()
        .route("/", get(|| async { Html("<p>Nocturne</p>") }))
        .route("/feed.json", get(|| async { "{}" }))
        .layer(from_fn_with_state(hook, layer::count));
    (r, rx)
}

fn send(r: &Router, m: Method, path: &str, head: HeaderMap) {
    let mut req = Request::builder()
        .method(m)
        .uri(path)
        .body(Body::empty())
        .unwrap();
    *req.headers_mut() = head;
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let res = rt.block_on(r.clone().oneshot(req)).unwrap();
    assert!(res.status().is_success() || res.status().as_u16() == 404);
}

fn drain(r: &Rig, rx: &Receiver<Hit>, u: &mut Uniques) -> usize {
    let hits: Vec<Hit> = rx.try_iter().collect();
    hits.iter().for_each(|h| step(&r.tally, u, h).unwrap());
    hits.len()
}

fn summary(r: &Rig) -> Value {
    r.tally.summary(0, 1_000_000).unwrap()
}

#[test]
fn staff_preview_curtain_head_and_non_html_never_count() {
    let (r, rx) = app(true);
    send(
        &r,
        Method::GET,
        "/",
        browser(&[(header::COOKIE.as_str(), "s=admin")]),
    );
    send(
        &r,
        Method::GET,
        "/",
        browser(&[(header::COOKIE.as_str(), "curtain_preview=t")]),
    );
    send(&r, Method::HEAD, "/", browser(&[]));
    send(&r, Method::GET, "/feed.json", browser(&[]));
    assert_eq!(rx.try_iter().count(), 0);
    send(&r, Method::GET, "/", browser(&[]));
    assert_eq!(rx.try_iter().count(), 1);
}

#[test]
fn disabled_counts_nothing() {
    let (r, rx) = app(false);
    send(&r, Method::GET, "/", browser(&[]));
    assert_eq!(rx.try_iter().count(), 0);
}

#[test]
fn gpc_and_dnt_land_only_in_the_anonymous_total() {
    let rg = rig("visits_anon");
    let (r, rx) = app(true);
    send(&r, Method::GET, "/", browser(&[("sec-gpc", "1")]));
    send(&r, Method::GET, "/", browser(&[("dnt", "1")]));
    send(&r, Method::GET, "/", browser(&[]));
    assert_eq!(drain(&rg, &rx, &mut Uniques::default()), 3);
    let s = summary(&rg);
    assert_eq!(
        (s["total"].as_i64(), s["anonymous"].as_i64()),
        (Some(1), Some(2))
    );
    assert_eq!(
        s["uniques"], 1,
        "anonymous views are not in the uniques set"
    );
}

#[test]
fn uniques_start_over_at_utc_midnight() {
    let rg = rig("visits_midnight");
    let (r, rx) = app(true);
    let mut u = Uniques::default();
    let ua = [("user-agent", "Mozilla/5.0 Nocturne/2")];
    for _ in 0..3 {
        send(&r, Method::GET, "/", browser(&ua));
    }
    send(&r, Method::GET, "/", browser(&[]));
    drain(&rg, &rx, &mut u);
    let s = summary(&rg);
    assert_eq!(
        (s["total"].as_i64(), s["uniques"].as_i64()),
        (Some(4), Some(2))
    );
    rg.set(NOON + DAY / 2); // 00:00 UTC next day
    send(&r, Method::GET, "/", browser(&ua));
    drain(&rg, &rx, &mut u);
    let days = summary(&rg)["days"].clone();
    assert_eq!(days[0]["uniques"], 2);
    assert_eq!(
        days[1]["uniques"], 1,
        "same visitor counts fresh on a new day"
    );
    assert_eq!(days[1]["day"], "2026-03-15");
}
