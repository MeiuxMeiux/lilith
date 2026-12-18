//! Kit for doctor_prod.rs (REL-17): a seeded temp Nocturne instance, the CLI run, row lookup.

use lilith_kernel::audit::{self, Event};
use lilith_store::{migrate, Store};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const RUNS: &str = include_str!("../../../../plugins/backups/migrations/0001_init.sql");
const DRILLS: &str = include_str!("../../../../plugins/backups/migrations/0002_drills.sql");
const HOUR: i64 = 3_600_000;

fn now() -> i64 {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock");
    i64::try_from(d.as_millis()).expect("ms")
}

/// A Nocturne instance: domain (or none), 0700 data dir, audit rows, one ok backup
/// `backup_h` hours old, and a drill with `drill` status (None = never drilled).
pub fn product(t: &Path, domain: bool, backup_h: i64, drill: Option<&str>) {
    let dom = if domain {
        "domain = \"nocturne.example\"\n"
    } else {
        ""
    };
    std::fs::write(
        t.join("lilith.toml"),
        format!("name = \"Nocturne\"\n{dom}data_dir = \"data\"\n"),
    )
    .expect("cfg");
    let db = t.join("data/db/lilith.sqlite");
    std::fs::create_dir_all(db.parent().expect("db dir")).expect("mkdir");
    std::fs::set_permissions(t.join("data"), std::fs::Permissions::from_mode(0o700))
        .expect("chmod");
    migrate::run(&db, &[audit::migration().expect("audit")]).expect("migrate");
    let s = Store::open(&db).expect("open");
    let ev = Event {
        actor: "nocturne-owner",
        action: "post.publish",
        target: "post:1",
        data: "{}",
    };
    audit::append(&s, ev).expect("append");
    s.write(|c| {
        let ddl: Vec<&str> = RUNS.lines().chain(DRILLS.lines()).filter(|l| !l.trim_start().starts_with("--")).collect();
        for sql in ddl.join("\n").split(';').filter(|q| !q.trim().is_empty()) {
            c.execute(sql, [])?;
        }
        let t = now() - backup_h * HOUR;
        c.execute("INSERT INTO backups_runs (id, started_at, finished_at, status) VALUES ('r1', ?1, ?1, 'ok')", [t])?;
        if let Some(st) = drill {
            let q = "INSERT INTO backups_drills (id, started_at, finished_at, status) VALUES ('d1', ?1, ?1, ?2)";
            c.execute(q, lilith_store::params![t, st])?;
        }
        Ok(())
    })
    .expect("seed");
}

/// Run doctor prod with only PATH (plus `extra`) in the env: (exit, stdout, envelope).
pub fn prod(t: &Path, extra: &[(&str, &str)]) -> (i32, String, Value) {
    let cfg = t.join("lilith.toml");
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args([
            "doctor",
            "prod",
            "--config",
            cfg.to_str().expect("utf8"),
            "--json",
        ])
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .envs(extra.iter().copied())
        .output()
        .expect("run");
    let s = String::from_utf8_lossy(&out.stdout).to_string();
    let v = serde_json::from_str(&s).unwrap_or(Value::Null);
    (out.status.code().unwrap_or(-1), s, v)
}

/// Status of row `id` anywhere in the envelope (ok data or the guard's data).
pub fn row(v: &Value, id: &str) -> String {
    match v {
        Value::Object(m) if m.get("id").and_then(Value::as_str) == Some(id) => {
            m["status"].as_str().unwrap_or("").into()
        }
        Value::Object(m) => m
            .values()
            .map(|x| row(x, id))
            .find(|s| !s.is_empty())
            .unwrap_or_default(),
        Value::Array(a) => a
            .iter()
            .map(|x| row(x, id))
            .find(|s| !s.is_empty())
            .unwrap_or_default(),
        _ => String::new(),
    }
}
