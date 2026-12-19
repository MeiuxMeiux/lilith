//! HEARTH-06: the wizard's step 0 rows. Each check: a pass and a made-to-fail case; the
//! route answers only through the HEARTH-02 gate.

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;

use crate::rig::{parse, rig};
use lilithd::wire::hearth::HEADER;
use lilithd::wire::hearth_doctor::{clock, data_dir, disk, port, CLOCK_FLOOR, DISK_WARN};

#[test]
fn port_loopback_passes_lan_warns_garbage_fails() {
    assert_eq!(port("127.0.0.1:8787").status, "pass");
    assert_eq!(port("[::1]:8787").status, "pass");
    assert_eq!(port("0.0.0.0:8787").status, "warn");
    let bad = port("localhost");
    assert_eq!(bad.status, "fail");
    assert!(bad.fix.is_some());
}

#[test]
fn disk_floors() {
    assert_eq!(disk(Some(DISK_WARN)).status, "pass");
    assert_eq!(disk(Some(DISK_WARN - 1)).status, "warn");
    let full = disk(Some(100 << 20));
    assert_eq!(full.status, "fail", "{}", full.detail);
    assert_eq!(disk(None).status, "warn", "unmeasured never passes");
}

#[test]
fn data_dir_present_passes_missing_fails() {
    let t = tempfile::tempdir().unwrap();
    assert_eq!(data_dir(t.path()).status, "pass");
    assert_eq!(data_dir(&t.path().join("nope")).status, "fail");
    let file = t.path().join("a-file");
    std::fs::write(&file, b"x").unwrap();
    assert_eq!(data_dir(&file).status, "fail", "a file is not a folder");
}

#[test]
fn clock_before_the_build_month_fails() {
    assert_eq!(clock(CLOCK_FLOOR + 86_400).status, "pass");
    assert_eq!(clock(0).status, "fail", "epoch (dead CMOS battery)");
    assert_eq!(clock(CLOCK_FLOOR - 1).status, "fail");
    assert_eq!(clock(u64::MAX / 2).status, "fail", "far future");
}

#[tokio::test]
async fn the_route_lists_four_rows_behind_the_gate() {
    let r = rig();
    let t = r.booted.wiring.hearth().enable("127.0.0.1:8787").unwrap();
    let t = t.unwrap();
    let get = |token: Option<&str>| {
        let mut b = Request::get("/hearth/api/doctor");
        if let Some(t) = token {
            b = b.header(HEADER, t);
        }
        let mut q = b.body(Body::empty()).unwrap();
        let peer: SocketAddr = "127.0.0.1:50000".parse().unwrap();
        q.extensions_mut().insert(ConnectInfo(peer));
        q
    };
    assert_eq!(r.send(get(None)).await.0, 404, "gated");
    let (code, _, text) = r.send(get(Some(&t))).await;
    assert_eq!(code, 200, "{text}");
    let v = parse(&text);
    let ids: Vec<&str> = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["port", "disk", "data_dir", "clock"]);
    assert_eq!(v["checks"][0]["status"], "pass", "{text}");
    assert_eq!(v["checks"][2]["status"], "pass", "{text}");
    assert!(v["ok"].is_boolean());
}
