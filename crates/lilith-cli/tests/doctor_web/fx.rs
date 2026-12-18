//! Shared fixtures for the doctor web tests: canned pages + headers recorded into a temp
//! replay dir (lilith-egress replay format). No test here touches the network.
#![allow(dead_code)]

use lilith_egress::{replay, Response};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const GOOD: &str = include_str!("good.html");
pub const BAD: &str = include_str!("bad.html");
pub const SAFE: &[(&str, &str)] = &[
    ("content-type", "text/html; charset=utf-8"),
    (
        "content-security-policy",
        "default-src 'self'; frame-ancestors 'none'",
    ),
    ("x-content-type-options", "nosniff"),
    ("strict-transport-security", "max-age=31536000"),
];
const HTML: &[(&str, &str)] = &[("content-type", "text/html")];
const XML: &[(&str, &str)] = &[("content-type", "application/xml")];

/// Record one response for (method, url) in `<t>/fx`.
pub fn fx(t: &Path, method: &str, url: &str, status: u16, headers: &[(&str, &str)], body: &[u8]) {
    let dir = t.join("fx");
    std::fs::create_dir_all(&dir).expect("fx dir");
    let resp = Response {
        status,
        url: url.into(),
        headers: headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        body: body.to_vec(),
    };
    replay::save(&dir, method, &resp).expect("save fixture");
}

fn img(t: &Path, url: &str, len: &str) {
    fx(
        t,
        "HEAD",
        url,
        200,
        &[("content-type", "image/png"), ("content-length", len)],
        b"",
    );
}

/// A healthy site at `origin` (page served with `headers`), its images and dotfile 404s.
pub fn site(t: &Path, origin: &str, headers: &[(&str, &str)], html: &str) {
    fx(
        t,
        "GET",
        &format!("{origin}/"),
        200,
        headers,
        html.as_bytes(),
    );
    img(t, &format!("{origin}/img/moon.png"), "1200");
    let map = format!("<urlset><url><loc>{origin}/</loc></url></urlset>");
    fx(
        t,
        "GET",
        &format!("{origin}/sitemap.xml"),
        200,
        XML,
        map.as_bytes(),
    );
    for p in ["/.env", "/.git/HEAD"] {
        fx(t, "GET", &format!("{origin}{p}"), 404, HTML, b"not found");
    }
}

/// The shared og:image every good page points at.
pub fn og(t: &Path) {
    img(t, "https://nocturne.example/og.png", "3000");
}

/// A broken site: weak meta, broken images, no security headers, a served .env.
pub fn bad_site(t: &Path) {
    let o = "https://bad.nocturne.example";
    fx(t, "GET", &format!("{o}/"), 200, HTML, BAD.as_bytes());
    fx(t, "HEAD", &format!("{o}/img/gone.png"), 404, HTML, b"");
    fx(t, "HEAD", &format!("{o}/img/page.png"), 200, HTML, b"");
    fx(
        t,
        "GET",
        &format!("{o}/.env"),
        200,
        &[("content-type", "text/plain")],
        b"SECRET=nocturne-fixture",
    );
    fx(
        t,
        "GET",
        &format!("{o}/.git/HEAD"),
        200,
        HTML,
        b"<html>app shell</html>",
    );
}

/// The nocturne skin tokens, copied in as `<t>/skin.css`.
pub fn skin(t: &Path) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins/nocturne/tokens.css");
    std::fs::copy(src, t.join("skin.css")).expect("copy skin");
}

/// `lilith doctor web <args> --json` in `t`, replaying `<t>/fx`: (exit code, envelope).
pub fn run(t: &Path, args: &[&str]) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(["doctor", "web"])
        .args(args)
        .arg("--json")
        .current_dir(t)
        .env("LILITH_DOCTOR_WEB_REPLAY", t.join("fx"))
        .output()
        .expect("run lilith");
    let text = String::from_utf8_lossy(&out.stdout);
    let v = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    (out.status.code().unwrap_or(-1), v)
}

/// Status of check `id` in an envelope (data sits beside error on a guard).
pub fn status<'a>(v: &'a Value, id: &str) -> &'a str {
    let rows = v["data"]["checks"].as_array().expect("checks");
    let row = rows.iter().find(|c| c["id"] == id);
    row.and_then(|c| c["status"].as_str())
        .unwrap_or_else(|| panic!("no {id} in {v}"))
}

/// Compare with tests/doctor_web/<name>.json; `LILITH_BLESS=1` rewrites it.
pub fn golden(name: &str, v: &Value) {
    let got = serde_json::to_string_pretty(v).expect("json") + "\n";
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/doctor_web/{name}.json"));
    if std::env::var_os("LILITH_BLESS").is_some() {
        std::fs::write(&path, &got).expect("bless");
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(got, want, "{name} differs; LILITH_BLESS=1 to accept");
}
