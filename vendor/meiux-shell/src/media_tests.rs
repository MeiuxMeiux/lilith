// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

use tauri::http::{Request, StatusCode};

use super::*;
use crate::core_start::CoreInfo;

/// The route an app maps `demo-track://abc` to.
fn track() -> Option<String> {
    Some("/v1/media/track/abc".into())
}

#[test]
fn no_core_answers_an_empty_404() {
    let request = Request::builder().uri("demo-track://abc").body(Vec::new()).unwrap();
    let response = tauri::async_runtime::block_on(answer("demo-track", track(), None, request));
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert!(response.body().is_empty());
}

#[test]
fn other_methods_are_405() {
    let info =
        CoreInfo { url: Some("http://127.0.0.1:9".into()), token: Some("t".into()), error: None };
    let request =
        Request::builder().method("POST").uri("demo-track://abc").body(Vec::new()).unwrap();
    let response =
        tauri::async_runtime::block_on(answer("demo-track", track(), Some(info), request));
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[test]
fn preflight_is_204_and_every_answer_carries_cors() {
    let info =
        CoreInfo { url: Some("http://127.0.0.1:9".into()), token: Some("t".into()), error: None };
    let request =
        Request::builder().method("OPTIONS").uri("demo-track://abc").body(Vec::new()).unwrap();
    let response =
        tauri::async_runtime::block_on(answer("demo-track", track(), Some(info), request));
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(response.headers()["access-control-allow-origin"], "*");
    assert!(response.headers()["access-control-expose-headers"]
        .to_str()
        .unwrap()
        .contains("content-range"));
    let request = Request::builder().uri("demo-track://abc").body(Vec::new()).unwrap();
    let missing = tauri::async_runtime::block_on(answer("demo-track", track(), None, request));
    assert_eq!(missing.headers()["access-control-allow-origin"], "*");
}

/// One-shot fake Core on loopback: answers `reply` and hands back the request head.
fn fake_core(reply: &'static [u8]) -> (String, std::thread::JoinHandle<String>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
            head.push(byte[0]);
        }
        stream.write_all(reply).unwrap();
        String::from_utf8(head).unwrap().to_ascii_lowercase()
    });
    (url, seen)
}

/// Card b-webview2-playback-start: the 206 WebView2's media loader accepted on
/// Windows (CDP capture in a manual Windows lane): Range and the bearer go to Core,
/// and status, type, length, Content-Range and Accept-Ranges come back verbatim,
/// with CORS added and hop-by-hop headers dropped.
#[test]
fn a_range_request_copies_cores_206_headers_back() {
    let (url, seen) = fake_core(
        b"HTTP/1.1 206 Partial Content\r\ncontent-type: audio/wav\r\ncontent-length: 4\r\n\
content-range: bytes 0-3/705644\r\naccept-ranges: bytes\r\ncache-control: no-store\r\n\
connection: close\r\n\r\nRIFF",
    );
    let info = CoreInfo { url: Some(url), token: Some("t0k".into()), error: None };
    let request = Request::builder()
        .uri("demo-track://localhost/abc?load=1")
        .header("range", "bytes=0-")
        .body(Vec::new())
        .unwrap();
    let response =
        tauri::async_runtime::block_on(answer("demo-track", track(), Some(info), request));
    let head = seen.join().unwrap();
    assert!(head.starts_with("get /v1/media/track/abc http/1.1"), "{head}");
    assert!(
        head.contains("range: bytes=0-") && head.contains("authorization: bearer t0k"),
        "{head}"
    );
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    let h = response.headers();
    assert_eq!(h["content-type"], "audio/wav");
    assert_eq!(h["content-length"], "4");
    assert_eq!(h["content-range"], "bytes 0-3/705644");
    assert_eq!(h["accept-ranges"], "bytes");
    assert_eq!(h["cache-control"], "no-store");
    assert_eq!(h["access-control-allow-origin"], "*");
    assert!(h.get("connection").is_none());
    assert_eq!(response.body().as_slice(), b"RIFF");
}
