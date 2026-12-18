//! DS-58 Nocturne fixture for the export tests: a temp product data dir whose database
//! holds the tickets, changelog and (optionally) roadmap migrations plus `fixture.sql`.

use lilith_store::migrate::{self, Migration};
use lilith_store::Store;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const FIXTURE: &str = include_str!("fixture.sql");

/// A temp data dir with `db/lilith.sqlite`: the plugins' own migrations, then the fixture.
pub fn product(with_roadmap: bool) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let db = tmp.path().join("db").join("lilith.sqlite");
    std::fs::create_dir_all(db.parent().expect("db dir")).expect("mkdir");
    let m = |p: &str, v: u32, sql: &str| Migration::new(p, v, sql).expect("migration");
    let mut ms = vec![
        m(
            "tickets",
            1,
            include_str!("../../../../plugins/tickets/migrations/0001_init.sql"),
        ),
        m(
            "tickets",
            2,
            include_str!("../../../../plugins/tickets/migrations/0002_charged.sql"),
        ),
        m(
            "tickets",
            3,
            include_str!("../../../../plugins/tickets/migrations/0003_anchor.sql"),
        ),
        m(
            "changelog",
            1,
            include_str!("../../../../plugins/changelog/migrations/0001_init.sql"),
        ),
    ];
    if with_roadmap {
        ms.push(m(
            "roadmap",
            1,
            include_str!("../../../../plugins/roadmap/migrations/0001_init.sql"),
        ));
    }
    migrate::run(&db, &ms).expect("migrate");
    let store = Store::open(&db).expect("open");
    store
        .write(|c| {
            for st in FIXTURE
                .split(";\n")
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let body: String = st
                    .lines()
                    .filter(|l| !l.starts_with("--"))
                    .collect::<Vec<_>>()
                    .join("\n");
                if with_roadmap || !body.contains("roadmap_") {
                    c.execute(&body, [])?;
                }
            }
            Ok(())
        })
        .expect("fixture");
    drop(store);
    (tmp, db)
}

pub fn export(dir: &Path, extra: &[&str]) -> (i32, Value) {
    let mut args = vec![
        "export",
        "support",
        "--data",
        dir.to_str().expect("utf8"),
        "--json",
    ];
    args.extend_from_slice(extra);
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(&args)
        .output()
        .expect("run");
    let v = serde_json::from_slice(&out.stdout).expect("json envelope");
    (out.status.code().unwrap_or(-1), v)
}

pub fn has_ipv4(s: &str) -> bool {
    s.split(|c: char| !c.is_ascii_digit() && c != '.').any(|t| {
        let p: Vec<&str> = t.split('.').collect();
        p.len() == 4 && p.iter().all(|x| !x.is_empty() && x.len() <= 3)
    })
}
