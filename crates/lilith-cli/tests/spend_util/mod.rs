//! W5-06 test helpers: a temp "Nocturne" product, the built `lilith`, direct cap rows.
//! Everything lives in a tempdir; caps are inserted as fixture rows (no CLI raises one).
#![allow(dead_code)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Product {
    pub dir: tempfile::TempDir,
}

impl Product {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let toml = "name = \"Nocturne\"\ndomain = \"nocturne.example\"\ndata_dir = \"data\"\n";
        std::fs::write(dir.path().join("lilith.toml"), toml).expect("toml");
        Product { dir }
    }

    pub fn config(&self) -> String {
        self.dir.path().join("lilith.toml").display().to_string()
    }

    pub fn db(&self) -> PathBuf {
        self.dir.path().join("data/db/lilith.sqlite")
    }

    /// `lilith <args> --json --config <toml>` -> (exit code, envelope).
    pub fn run(&self, args: &[&str]) -> (i32, Value) {
        let mut a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        a.extend(["--json".into(), "--config".into(), self.config()]);
        lilith(self.dir.path(), &a)
    }

    /// Fixture cap row (the test plays the owner; the CLI has no way to do this).
    pub fn cap(&self, scope: &str, period: &str, micros: i64) {
        self.run(&["spend", "status"]); // creates + migrates the db
        let s = lilith_store::Store::open(self.db()).expect("open");
        s.write(|t| {
            t.execute(
                "INSERT INTO ledger_caps (scope, period, cap_micros, set_ms, set_by)
                 VALUES (?1, ?2, ?3, 0, 'test-owner')",
                (scope, period, micros),
            )
        })
        .expect("cap row");
    }

    /// (held, committed) micros this month for `scope`.
    pub fn month(&self, scope: &str) -> (u64, u64) {
        let (code, v) = self.run(&["spend", "status", "--scope", scope]);
        assert_eq!(code, 0, "{v}");
        let m = &v["data"]["scopes"][0]["month"];
        let n = |k: &str| m[k].as_u64().expect("micros");
        (n("held_micros"), n("committed_micros"))
    }
}

/// Run the built binary in `cwd` and parse its stdout envelope.
pub fn lilith(cwd: &Path, args: &[String]) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run lilith");
    let text = String::from_utf8_lossy(&out.stdout);
    let v = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    (out.status.code().unwrap_or(-1), v)
}
