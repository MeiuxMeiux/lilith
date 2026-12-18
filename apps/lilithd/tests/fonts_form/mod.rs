//! Shared by the font upload tests: a real woff2 (or one padded to a size) and the panel's multipart form.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::Request;

use super::rig::{Rig, Who};

const B: &str = "----nocturne7";

/// A real vendored face (OFL), so it passes the BETA-UP-02 structural check.
pub const LORA: &[u8] = include_bytes!("../../../../ui/kit/fonts/files/lora-normal.woff2");

pub fn woff2() -> Vec<u8> {
    LORA.to_vec()
}

/// The real face grown to `n` bytes by a zero-filled private-data block (4-aligned,
/// after the compressed data), with the header's length and priv fields to match.
pub fn woff2_of(n: usize) -> Vec<u8> {
    let mut v = woff2();
    assert!(v[28..48].iter().all(|b| *b == 0), "no meta/priv block yet");
    let at = v.len().next_multiple_of(4);
    assert!(n > at);
    v.resize(n, 0);
    for (off, val) in [(8, n), (40, at), (44, n - at)] {
        v[off..off + 4].copy_from_slice(&(val as u32).to_be_bytes());
    }
    v
}

/// BETA-UP-02 builders for hostile woff2s: brotli at quality 1 (bombs stay fast).
pub fn br(data: &[u8]) -> Vec<u8> {
    let mut w = brotli::CompressorWriter::new(Vec::new(), 4096, 1, 22);
    std::io::Write::write_all(&mut w, data).unwrap();
    w.into_inner()
}

pub fn base128(mut v: u32) -> Vec<u8> {
    let mut out = vec![(v & 0x7F) as u8];
    while v > 0x7F {
        v >>= 7;
        out.insert(0, (v & 0x7F) as u8 | 0x80);
    }
    out
}

/// A woff2 with `n` tables, directory bytes `dir` and compressed block `comp`.
pub fn mk(n: u16, dir: &[u8], comp: &[u8]) -> Vec<u8> {
    let mut v = vec![0u8; 48];
    v[..4].copy_from_slice(b"wOF2");
    v[4..8].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    v[12..14].copy_from_slice(&n.to_be_bytes());
    v[20..24].copy_from_slice(&(comp.len() as u32).to_be_bytes());
    v.extend_from_slice(dir);
    v.extend_from_slice(comp);
    let len = v.len() as u32;
    v[8..12].copy_from_slice(&len.to_be_bytes());
    v
}

/// One null-transformed `head` table claiming `claim` bytes, holding `comp`.
pub fn head(claim: u32, comp: &[u8]) -> Vec<u8> {
    let mut dir = vec![0x01];
    dir.extend(base128(claim));
    mk(1, &dir, comp)
}

pub fn set(mut v: Vec<u8>, at: usize, val: u32) -> Vec<u8> {
    v[at..at + 4].copy_from_slice(&val.to_be_bytes());
    v
}

pub fn form(family: &str, note: &str, file: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    for (k, val) in [
        ("family", family),
        ("licence", "OFL-1.1"),
        ("licence_text", note),
        ("kind", "woff2"),
    ] {
        v.extend(
            format!("--{B}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{val}\r\n")
                .bytes(),
        );
    }
    v.extend(
        format!(
            "--{B}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"f.woff2\"\r\n\r\n"
        )
        .bytes(),
    );
    v.extend_from_slice(file);
    v.extend(format!("\r\n--{B}--\r\n").bytes());
    v
}

pub async fn post(r: &Rig, who: &Who, csrf: bool, body: Vec<u8>) -> (u16, String) {
    let mut b = Request::post("/admin/api/fonts")
        .header("cookie", who.cookie())
        .header("content-type", format!("multipart/form-data; boundary={B}"));
    if csrf {
        b = b.header("x-csrf-token", &who.issued.csrf);
    }
    let (code, _, text) = r.send(b.body(Body::from(body)).unwrap()).await;
    (code, text)
}
