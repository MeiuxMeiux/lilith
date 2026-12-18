//! OSS-RELEASE §3 vault inventory: no route returns a secret. A canary value goes into the
//! vault through the real API, every compiled plugin is on, then every GET in
//! `perms::ROUTES` is fetched as a stepped-up owner (the widest reader there is) and no
//! body may hold the value or any 8-char slice of it; the vault list shows the last four
//! only. MCP has its own inventory (lilith-mcp tests/inventory.rs); the vault API its own.

use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use lilithd::perms::table;

use crate::rig::{self, parse};

/// Built at run time so no secret-shaped literal sits in the tree.
fn canary() -> String {
    // The random 16 chars of a ULID only: its time prefix matches ids minted the same ms.
    let id = lilith_store::Ulid::new().to_string().to_lowercase();
    format!("nocturne-canary-{}", &id[10..])
}

fn sample(path: &str) -> String {
    let seg = |s: &str| match s.starts_with('{') {
        true => "nocturne".to_string(),
        false => s.to_string(),
    };
    path.split('/').map(seg).collect::<Vec<_>>().join("/")
}

/// Every 8-char window of the part a reader must never see (all but the last four).
fn shards(secret: &str) -> Vec<&str> {
    let hidden = &secret[..secret.len() - 4];
    (0..=hidden.len() - 8).map(|i| &hidden[i..i + 8]).collect()
}

fn leaks(body: &str, secret: &str) -> Option<String> {
    let low = body.to_lowercase();
    shards(secret)
        .into_iter()
        .find(|s| s.chars().any(|c| c.is_ascii_digit()) && low.contains(s))
        .map(str::to_string)
}

#[tokio::test]
async fn no_get_route_returns_a_vault_secret() {
    let r = rig::with_book(rig::BOOK);
    r.enable_all();
    let o = r.step_up(&r.owner());
    let secret = canary();
    let put = Request::put("/admin/api/vault/secrets/nocturne/api")
        .header("cookie", o.cookie())
        .header("x-csrf-token", &o.issued.csrf)
        .body(Body::from(secret.clone()))
        .unwrap();
    let (code, _, body) = r.send(put).await;
    assert!(code < 300, "vault set: {code} {body}");
    assert_eq!(
        leaks(&body, &secret),
        None,
        "vault set echoes the value: {body}"
    );
    let (_, _, list) = r
        .call("GET", "/admin/api/vault/secrets", Some(&o), false, None)
        .await;
    let rows = parse(&list)["secrets"].as_array().unwrap().len();
    assert_eq!(rows, 1, "the canary is stored: {list}");
    assert!(
        list.contains(&secret[secret.len() - 4..]),
        "last four shown: {list}"
    );

    let mut seen = 0;
    let mut slow = Vec::new();
    for (m, p, _) in table().into_iter().filter(|(m, _, _)| m == "GET") {
        let url = sample(&p);
        let fut = r.call(&m, &url, Some(&o), false, None);
        let Ok((code, _, body)) = tokio::time::timeout(Duration::from_secs(10), fut).await else {
            slow.push(url);
            continue;
        };
        seen += 1;
        if let Some(s) = leaks(&body, &secret) {
            panic!("GET {url} ({code}) returns the vault secret ({s}): {body}");
        }
    }
    assert!(seen > 40, "swept too few GET routes: {seen}");
    assert!(
        slow.is_empty(),
        "GET routes that never answered (streams?): {slow:?}"
    );
}

#[test]
fn shards_catch_a_slice_and_spare_the_last_four() {
    let s = "nocturne-canary-01abcdefgh2345";
    assert!(leaks("x canary-01abc y", s).is_some());
    assert!(leaks("…2345", s).is_none());
}
