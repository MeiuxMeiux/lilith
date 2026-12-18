//! Golden cases for the CLI JSON contract: one success and the error classes per command.
//! `LILITH_BLESS=1 cargo test -p lilith-cli --test contract_golden` rewrites tests/golden.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

pub type Setup = fn(&Path) -> Vec<String>;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn p(t: &Path, rel: &str) -> String {
    t.join(rel).to_str().expect("utf8 temp path").to_string()
}

fn new_args(t: &Path) -> Vec<String> {
    let mut a = s(&["new", "nocturne", "--dir"]);
    a.extend([p(t, "n"), "--json".into(), "--no-git".into()]);
    a
}

/// A "Nocturne" product with mail at <tmp>/n (optionally broken), then `verb id`.
fn addrm(t: &Path, verb: &str, id: &str, broken: bool) -> Vec<String> {
    lilith(&[new_args(t), s(&["--plugins", "mail"])].concat());
    if broken {
        std::fs::write(t.join("n/lilith.toml"), "[product\n").expect("break");
    }
    let mut v = s(&[verb, id, "--json", "--dir"]);
    v.push(p(t, "n"));
    v
}

/// (golden name, expected exit code, setup returning the argv)
pub const CASES: &[(&str, i32, Setup)] = &[
    ("help_ok", 0, |_| s(&["help", "--json"])),
    ("help_usage", 2, |_| s(&["help", "bogus", "--json"])),
    ("unknown_usage", 2, |_| s(&["bogus", "--json"])),
    ("version_ok", 0, |_| s(&["version", "--json"])),
    ("version_usage", 2, |_| s(&["version", "extra", "--json"])),
    ("add_ok", 0, |t| addrm(t, "add", "content", false)),
    ("add_usage", 2, |t| addrm(t, "add", "nocturne-games", false)),
    ("add_guard", 5, |t| addrm(t, "add", "content", true)),
    ("remove_ok", 0, |t| addrm(t, "remove", "mail", false)),
    ("remove_usage", 2, |t| {
        addrm(t, "remove", "nocturne-games", false)
    }),
    ("remove_guard", 5, |t| addrm(t, "remove", "mail", true)),
    ("dev_ok", 0, |t| {
        let mut a = s(&["dev", "--dry-run", "--json", "--config", "--dir"]);
        a.insert(4, p(t, "none.toml"));
        a.push(p(t, "d"));
        a
    }),
    ("dev_usage", 2, |_| s(&["dev", "--bogus", "--json"])),
    ("dev_guard", 5, |t| {
        std::fs::write(t.join(".lilith-production"), "").expect("marker");
        let mut a = s(&["dev", "--dry-run", "--json", "--config", "--dir"]);
        a.insert(4, "/nonexistent.toml".into());
        a.push(p(t, "d"));
        a
    }),
    ("doctor_usage", 2, |_| s(&["doctor", "extra", "--json"])),
    ("new_ok", 0, new_args),
    ("new_desktop_ok", 0, |t| {
        [new_args(t), s(&["--targets", "web,desktop"])].concat()
    }),
    ("new_usage", 2, |t| {
        let mut a = new_args(t);
        a[1] = "Nocturne".into();
        a
    }),
    ("new_conflict", 6, |t| {
        let a = new_args(t);
        lilith(&a);
        std::fs::write(t.join("n/README.md"), "# mine\n").expect("edit");
        a
    }),
    ("new_needs_human", 3, |t| {
        std::fs::create_dir_all(t.join("n")).expect("mkdir");
        std::fs::write(t.join("n/notes.txt"), "mine\n").expect("write");
        new_args(t)
    }),
    ("plugin_new_ok", 0, |t| {
        let mut a = s(&["plugin", "new", "nocturne-extras", "--json"]);
        a.insert(3, p(t, "p"));
        a
    }),
    ("plugin_new_usage", 2, |t| {
        let mut a = s(&["plugin", "new", "Bad_Id", "--json"]);
        a.insert(3, p(t, "p"));
        a
    }),
    ("plugin_new_conflict", 6, |t| {
        std::fs::create_dir_all(t.join("p")).expect("mkdir");
        let mut a = s(&["plugin", "new", "nocturne-extras", "--json"]);
        a.insert(3, p(t, "p"));
        a
    }),
    ("plugin_new_internal", 10, |t| {
        std::fs::write(t.join("file"), "x\n").expect("write");
        let mut a = s(&["plugin", "new", "nocturne-extras", "--json"]);
        a.insert(3, p(t, "file/p"));
        a
    }),
];

pub fn lilith(args: &[String]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(args)
        .output()
        .expect("run lilith")
}

pub fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

/// Run a case in a fresh temp dir; stdout with the temp path and version normalized.
pub fn run(setup: Setup) -> (i32, String) {
    let t = tempfile::tempdir().expect("tempdir");
    let out = lilith(&setup(t.path()));
    let text = String::from_utf8(out.stdout).expect("utf8 stdout");
    let text = text
        .replace(t.path().to_str().expect("utf8"), "<tmp>")
        .replace(
            &format!("\"version\": \"{}\"", env!("CARGO_PKG_VERSION")),
            "\"version\": \"<version>\"",
        );
    (out.status.code().unwrap_or(-1), text)
}

/// Compare with (or, under LILITH_BLESS=1, write) a golden file.
pub fn check(name: &str, got: &str) {
    let path = golden_dir().join(name);
    if std::env::var_os("LILITH_BLESS").is_some() {
        std::fs::write(&path, got).expect("write golden");
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        got, want,
        "{name} differs from golden; LILITH_BLESS=1 to accept"
    );
}
