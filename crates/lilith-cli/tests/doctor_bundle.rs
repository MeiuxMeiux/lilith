//! W6-03a `lilith doctor bundle` leak test: a temp product seeded with canary secrets
//! (vault value, token, cookie, email, long hex) yields an archive holding none of them
//! (every member scanned byte by byte), never the vault or db file, and a second run
//! writes a NEW file without touching the first. Temp dirs only.
#[path = "doctor_selftest.rs"]
#[allow(dead_code)]
mod selftest;
use selftest::{lilith, product};
use std::path::{Path, PathBuf};

const VAULT: &str = "nocturne-vault-canary-plaintext";
const TOKEN: &str = "lt_nocturne_canary_token_value";
const COOKIE: &str = "nocturne-session-cookie-canary";
const EMAIL: &str = "canary.owner@nocturne.example";
const HEX: &str = "c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00";
const CANARIES: &[&str] = &[VAULT, TOKEN, COOKIE, EMAIL, HEX];

fn seed(t: &Path) {
    product(t);
    let d = t.join("data");
    std::fs::write(d.join("vault.master"), VAULT).expect("master");
    let cfg = format!(
        "name = \"Nocturne\"\ndata_dir = \"data\"\nsmtp_password = \"{TOKEN}\"\nnote = \"{HEX}\"\n"
    );
    std::fs::write(t.join("lilith.toml"), cfg).expect("cfg");
    let log = d.join("logs").join("app.log");
    let body = format!(
        "boot ok\nGET / Authorization: Bearer {TOKEN}\nSet-Cookie: __Host-s={COOKIE}\n\
         signup {EMAIL}\nsecret {VAULT}\nhash {HEX}\nsession={COOKIE}\n"
    );
    std::fs::write(log, body).expect("log");
}

fn bundle(t: &Path) -> (PathBuf, serde_json::Value) {
    let (code, v) = lilith(t, &["doctor", "bundle", "--out", "out", "--json"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["schema"], "lilith.cli/doctor@3", "{v}");
    (PathBuf::from(v["data"]["path"].as_str().expect("path")), v)
}

/// ustar members (name, bytes).
fn members(b: &[u8]) -> Vec<(String, Vec<u8>)> {
    let (mut out, mut at) = (Vec::new(), 0);
    while at + 512 <= b.len() && b[at] != 0 {
        let name = String::from_utf8_lossy(&b[at..at + 100])
            .trim_end_matches('\0')
            .to_string();
        let size = String::from_utf8_lossy(&b[at + 124..at + 135]).to_string();
        let size = usize::from_str_radix(size.trim_matches(['\0', ' ']), 8).expect("size");
        out.push((name, b[at + 512..at + 512 + size].to_vec()));
        at += 512 + size.div_ceil(512) * 512;
    }
    out
}

fn has(hay: &[u8], needle: &str) -> bool {
    hay.windows(needle.len()).any(|w| w == needle.as_bytes())
}

#[test]
fn bundle_holds_no_canary_and_no_vault_or_db_file() {
    let t = tempfile::tempdir().expect("tempdir");
    seed(t.path());
    std::fs::create_dir(t.path().join("out")).expect("out");
    let (path, v) = bundle(t.path());
    let bytes = std::fs::read(t.path().join(&path)).expect("archive");
    let ms = members(&bytes);
    let names: Vec<&str> = ms.iter().map(|m| m.0.as_str()).collect();
    let want = [
        "doctor.json",
        "versions.json",
        "config.json",
        "logs/app.log",
        "schema.json",
    ];
    assert_eq!(names, want, "{v}");
    assert_eq!(v["data"]["members"], serde_json::json!(want));
    for (name, body) in &ms {
        for c in CANARIES {
            assert!(
                !has(body, c),
                "{c} leaked in {name}:\n{}",
                String::from_utf8_lossy(body)
            );
        }
    }
    for c in CANARIES {
        assert!(!has(&bytes, c), "{c} leaked in the archive");
    }
    let schema = String::from_utf8_lossy(&ms[4].1).to_string();
    assert!(
        schema.contains("\"notes\"") && !schema.contains("row data"),
        "{schema}"
    );
    assert!(String::from_utf8_lossy(&ms[3].1).contains("boot ok"));
}

#[test]
fn bundle_never_overwrites_and_rejects_a_missing_out_dir() {
    let t = tempfile::tempdir().expect("tempdir");
    seed(t.path());
    std::fs::create_dir(t.path().join("out")).expect("out");
    let (p1, _) = bundle(t.path());
    let first = std::fs::read(t.path().join(&p1)).expect("first");
    let (p2, _) = bundle(t.path());
    assert_ne!(p1, p2);
    assert_eq!(
        std::fs::read(t.path().join(&p1)).expect("first again"),
        first
    );
    let (code, v) = lilith(t.path(), &["doctor", "bundle", "--out", "nope", "--json"]);
    assert_eq!(code, 2, "{v}");
    assert_eq!(v["error"]["code"], "usage");
}
