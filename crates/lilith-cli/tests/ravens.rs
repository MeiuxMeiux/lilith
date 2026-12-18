//! W8-03: `lilith ravens probe` against replay fixtures (no network).
use lilith_egress::{replay, Response};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn lilith(dir: &Path, args: &[&str], replay_dir: Option<&Path>) -> (i32, Value) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lilith"));
    c.args(args).arg("--json").current_dir(dir);
    if let Some(r) = replay_dir {
        c.env("LILITH_DOCTOR_WEB_REPLAY", r);
    }
    let out = c.output().expect("run lilith");
    (
        out.status.code().unwrap_or(-1),
        serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
    )
}

fn fx(dir: &Path, url: &str, status: u16, ty: &str, body: &[u8]) {
    let r = Response {
        status,
        url: url.into(),
        headers: vec![("content-type".into(), ty.into())],
        body: body.to_vec(),
    };
    replay::save(dir, "GET", &r).expect("fixture");
}

#[test]
fn ravens_probe_passes_a_clean_site_and_fails_a_served_env() {
    let d = tempfile::tempdir().expect("tmp");
    let fx_dir = d.path().join("fx");
    std::fs::create_dir(&fx_dir).expect("fx");
    fx(
        &fx_dir,
        "https://nocturne.example/",
        200,
        "text/html",
        b"<html></html>",
    );
    fx(
        &fx_dir,
        "https://nocturne.example/.git/HEAD",
        404,
        "text/html",
        b"no",
    );
    fx(
        &fx_dir,
        "https://nocturne.example/.env",
        404,
        "text/html",
        b"no",
    );
    let (code, v) = lilith(
        d.path(),
        &["ravens", "probe", "nocturne.example"],
        Some(&fx_dir),
    );
    assert_eq!(code, 0, "{v}");
    let bad = d.path().join("bad");
    std::fs::create_dir(&bad).expect("bad");
    fx(
        &bad,
        "https://nocturne.example/",
        200,
        "text/html",
        b"<html></html>",
    );
    fx(
        &bad,
        "https://nocturne.example/.git/HEAD",
        404,
        "text/html",
        b"no",
    );
    fx(
        &bad,
        "https://nocturne.example/.env",
        200,
        "text/plain",
        b"APP_KEY=x\nDB_PASS=y\n",
    );
    let (code, v) = lilith(
        d.path(),
        &["ravens", "probe", "nocturne.example"],
        Some(&bad),
    );
    assert_eq!(code, 5, "{v}");
}
