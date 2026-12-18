//! `lilith doctor selftest` (card W6-03a): the doctor checks, then live probes of the data
//! dir: write/fsync/read one temp file in `<data>/tmp` (removed after), the database
//! opened read-only with `PRAGMA quick_check`, the migration versions, and clock skew
//! against the temp file's mtime. Same rows and schema as `lilith doctor` (doctor@3).
//! It never writes the database or any file outside `<data>/tmp`.

use super::selftest_db as db;
use super::{probe::Probe, Check, Ctx};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, SystemTime};

const MAX_SKEW: Duration = Duration::from_secs(120);

pub fn run(p: &dyn Probe, ctx: &Ctx) -> Vec<Check> {
    let mut out = super::run(p, ctx);
    let Some(root) = &ctx.data_dir else {
        out.push(Check::warn(
            "selftest",
            "no data dir: live probes skipped",
            "run inside a product repo, or pass --config <lilith.toml>",
        ));
        return out;
    };
    let layout = lilith_kernel::config::DataDir::new(root.as_path());
    out.extend(tmp_io(&layout.tmp()));
    out.extend(database(&layout.database()));
    out
}

/// Temp-file round trip, then clock skew from the same file's mtime.
fn tmp_io(dir: &Path) -> Vec<Check> {
    let id = "selftest.tmp_io";
    if !dir.is_dir() {
        let fix = "start lilithd once; it creates the data dir layout";
        return vec![Check::warn(id, format!("{} missing", dir.display()), fix)];
    }
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = dir.join(format!(
        "doctor-selftest-{}-{nanos}.tmp",
        std::process::id()
    ));
    let r = round_trip(&path);
    let _ = std::fs::remove_file(&path);
    match r {
        Ok(mtime) => vec![
            Check::pass(
                id,
                format!("write, fsync and read back in {}", dir.display()),
            ),
            skew(mtime),
        ],
        Err(e) => vec![Check::fail(
            id,
            format!("temp file in {}: {e}", dir.display()),
            format!(
                "check {} is writable by this user and the disk is healthy",
                dir.display()
            ),
        )],
    }
}

fn round_trip(path: &Path) -> std::io::Result<SystemTime> {
    let body: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    f.write_all(&body)?;
    f.sync_all()?;
    drop(f);
    let mut back = Vec::new();
    std::fs::File::open(path)?.read_to_end(&mut back)?;
    if back != body {
        return Err(std::io::Error::other(
            "read back differs from what was written",
        ));
    }
    std::fs::metadata(path)?.modified()
}

fn skew(mtime: SystemTime) -> Check {
    let id = "selftest.clock";
    let now = SystemTime::now();
    let d = now
        .duration_since(mtime)
        .or_else(|_| mtime.duration_since(now))
        .unwrap_or_default();
    if d > MAX_SKEW {
        let fix = "sync the clock (timedatectl set-ntp true) or check the filesystem time";
        return Check::warn(
            id,
            format!("clock and file mtime differ by {}s", d.as_secs()),
            fix,
        );
    }
    Check::pass(
        id,
        format!("clock vs file mtime within {}s", MAX_SKEW.as_secs()),
    )
}

fn database(path: &Path) -> Vec<Check> {
    if !path.is_file() {
        return vec![Check::warn(
            "selftest.db",
            format!("no database at {} yet", path.display()),
            "start lilithd once; it creates and migrates the database",
        )];
    }
    let s = match db::open_ro(path) {
        Ok(s) => s,
        Err(e) => {
            let fix = "check the db file's owner and mode; stop and restart lilithd once";
            return vec![Check::fail("selftest.db", e, fix)];
        }
    };
    let mut out = vec![Check::pass("selftest.db", "opened read-only")];
    out.push(match db::quick_check(&s) {
        Ok(v) if v == "ok" => Check::pass("selftest.db_check", "PRAGMA quick_check: ok"),
        Ok(v) => Check::fail("selftest.db_check", format!("quick_check: {v}"), RESTORE),
        Err(e) => Check::fail("selftest.db_check", e, RESTORE),
    });
    out.push(match db::migrations(&s) {
        Ok(Some(v)) if !v.is_empty() => Check::pass("selftest.migrations", v.join(", ")),
        Ok(_) => Check::warn(
            "selftest.migrations",
            "no migrations recorded",
            "start lilithd once; it applies migrations on boot",
        ),
        Err(e) => Check::fail("selftest.migrations", e, RESTORE),
    });
    out
}

const RESTORE: &str =
    "restore the newest backup to a NEW file; the owner switches to it (old file kept)";
