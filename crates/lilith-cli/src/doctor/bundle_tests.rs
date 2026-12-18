//! Bundle unit tests with a recording [`Files`] fake: vault, key and database paths never
//! reach `open`, config keys outside the allowlist are "[redacted]", logs are redacted.

use super::super::bundle_files::{Files, Gate};
use super::super::fake::Fake;
use super::super::{redact, Check, Ctx};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

const CANARY_TOKEN: &str = "nocturne_tok_7f3a9c2e8b1d4f60a5e7c9b2d4f6a8c0";

struct Rec {
    opens: RefCell<Vec<PathBuf>>,
}

impl Files for Rec {
    fn open(&self, path: &Path) -> Option<String> {
        self.opens.borrow_mut().push(path.to_path_buf());
        Some(match path.extension().and_then(|e| e.to_str()) {
            Some("toml") => format!("name = \"Nocturne\"\nmail_token = \"{CANARY_TOKEN}\"\n[storage]\nendpoint = \"https://u:p@x.example\"\nregion = \"r1\"\n"),
            _ => format!("boot ok\nauth Bearer {CANARY_TOKEN}\nmail to owner@nocturne.example\nfingerprint=1a2b3c4d5e6f7a8b\n"),
        })
    }
    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        [
            "app.log",
            "vault.log",
            "keys.log",
            "lilith.sqlite",
            "notes.txt",
        ]
        .iter()
        .map(|n| dir.join(n))
        .chain([PathBuf::from("/n/data/vault.master")])
        .collect()
    }
    fn regular(&self, _: &Path) -> bool {
        true
    }
}

#[test]
fn gate_never_opens_vault_key_or_db_and_redacts_everything() {
    let rec = Rec {
        opens: RefCell::new(Vec::new()),
    };
    let gate = Gate {
        files: &rec,
        config: PathBuf::from("/n/lilith.toml"),
        logs: PathBuf::from("/n/data/logs"),
    };
    let ctx = Ctx {
        repo: PathBuf::from("/n"),
        data_dir: Some(PathBuf::from("/n/data")),
        ..Ctx::default()
    };
    assert_eq!(gate.read(Path::new("/n/data/vault.master")), None);
    assert_eq!(gate.read(Path::new("/n/data/db/lilith.sqlite")), None);
    let checks = vec![Check::pass("config", "ok")];
    let members = super::members(&Fake::default(), &gate, &ctx, &checks);
    let opened: Vec<String> = rec
        .opens
        .borrow()
        .iter()
        .map(|p| p.display().to_string())
        .collect();
    assert_eq!(opened, ["/n/lilith.toml", "/n/data/logs/app.log"]);
    let names: Vec<&str> = members.iter().map(|m| m.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "doctor.json",
            "versions.json",
            "config.json",
            "logs/app.log",
            "schema.json"
        ]
    );
    let all: Vec<u8> = members.iter().flat_map(|m| m.1.clone()).collect();
    let all = String::from_utf8_lossy(&all);
    for bad in [
        CANARY_TOKEN,
        "owner@nocturne.example",
        "u:p@",
        "1a2b3c4d5e6f",
    ] {
        assert!(!all.contains(bad), "{bad} leaked:\n{all}");
    }
    assert!(
        all.contains("\"region\": \"r1\"") && all.contains("****7a8b"),
        "{all}"
    );
    assert!(all.contains("\"mail_token\": \"[redacted]\""), "{all}");
}

#[test]
fn archive_round_trips_and_never_overwrites() {
    let t = tempfile::tempdir().expect("tempdir");
    let m = vec![("a.json".to_string(), b"{}".to_vec())];
    let p1 = super::write(t.path(), 7, &m).expect("first");
    let before = std::fs::read(&p1).expect("read");
    let p2 = super::write(t.path(), 7, &m).expect("second");
    assert_ne!(p1, p2);
    assert_eq!(std::fs::read(&p1).expect("read"), before);
    assert_eq!(super::tar::members(&before), m);
}

#[test]
fn redact_lines() {
    let cases = [
        ("Cookie: __Host-s=abc", "Cookie: [redacted]"),
        ("token=abc def", "token=[redacted] def"),
        ("api_key: xyz", "api_key: [redacted]"),
        ("hi a.b@c.example!", "hi [email]"),
        ("h 0123456789abcdef0123456789abcdef", "h [redacted]"),
        ("short deadbeef ok", "short deadbeef ok"),
        ("fp 1a2b3c4d5e6f7a8b", "fp ****7a8b"),
    ];
    for (i, want) in cases {
        assert_eq!(redact::line(i), want, "{i}");
    }
}

#[path = "redact_tests.rs"]
mod redact_tests;
