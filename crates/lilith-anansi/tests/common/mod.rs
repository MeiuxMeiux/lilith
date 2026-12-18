//! Shared rig: a temp-dir store with the Anansi migration, a manual clock, and helpers
//! to render tokens and submit a form either straight to `judge` or through the layer.
#![allow(dead_code)]

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode},
    routing::post,
    Extension, Router,
};
use lilith_anansi::{migrations, Anansi, Held, Outcome, PolicySet, Verdict};
use lilith_kernel::limits::{Clock, ManualClock, Salt};
use lilith_store::{migrate, Store};
use std::{net::SocketAddr, sync::Arc};
use tower::ServiceExt;

pub const T0: u64 = 1_800_000_000_000;
pub const OK: &str = "{\"ok\":true}";

pub struct Rig {
    pub anansi: Anansi,
    pub clock: ManualClock,
    pub held: Held,
    _dir: tempfile::TempDir,
}

pub fn rig(toml: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    migrate::run(&path, &migrations().unwrap()).unwrap();
    let held = Held::new(Store::open(&path).unwrap());
    let clock = ManualClock::at(T0);
    let arc: Arc<dyn Clock> = Arc::new(clock.clone());
    let set = PolicySet::from_toml(toml).unwrap();
    let anansi = Anansi::new(&set, Salt::generate(), arc, held.clone()).unwrap();
    Rig {
        anansi,
        clock,
        held,
        _dir: dir,
    }
}

/// Render the form at `/contact`, wait 3 s, and return a filled body.
pub fn fill(r: &Rig, extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let t = r.anansi.issue("/contact").unwrap();
    r.clock.advance(3_000);
    let mut f = vec![
        ("_t".to_string(), t.time),
        ("_n".to_string(), t.nonce),
        ("website".to_string(), String::new()),
    ];
    f.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    f
}

pub fn judge(r: &Rig, ip: &str, extra: &[(&str, &str)]) -> Outcome {
    let f = fill(r, extra);
    r.anansi.judge("/contact", &f, ip.parse().unwrap()).unwrap()
}

pub fn encode(fields: &[(String, String)]) -> String {
    form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish()
}

/// `/contact` behind the layer; the handler echoes the verdict it was given.
pub fn app(r: &Rig) -> Router {
    let routes = Router::new().route(
        "/contact",
        post(|Extension(v): Extension<Verdict>| async move {
            (
                [
                    ("content-type", "application/json"),
                    ("x-verdict", v.as_str()),
                ],
                OK,
            )
        }),
    );
    r.anansi.apply(routes)
}

pub struct Got {
    pub status: StatusCode,
    pub ctype: String,
    pub verdict: Option<String>,
    pub body: String,
}

pub async fn send(app: &Router, peer: &str, xff: Option<&str>, body: String) -> Got {
    let mut req = Request::post("/contact")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .unwrap();
    // `\n` separates header lines: "a\nb" sends two X-Forwarded-For lines.
    for line in xff.into_iter().flat_map(|x| x.split('\n')) {
        req.headers_mut()
            .append("x-forwarded-for", line.parse().unwrap());
    }
    let addr: SocketAddr = format!("{peer}:4000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    let res = app.clone().oneshot(req).await.unwrap();
    let h = |n: &str| {
        res.headers()
            .get(n)
            .map(|v| v.to_str().unwrap().to_string())
    };
    let (status, ctype, verdict) = (
        res.status(),
        h("content-type").unwrap_or_default(),
        h("x-verdict"),
    );
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    Got {
        status,
        ctype,
        verdict,
        body: String::from_utf8(bytes.to_vec()).unwrap(),
    }
}
