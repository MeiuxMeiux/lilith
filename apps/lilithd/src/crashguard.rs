//! Crashguard (W6-03b): every start appends a `boot` record to `<data>/run/boots.log`, a
//! clean shutdown appends `clean`. When the last N starts (default 3) all fell within W
//! (default 10 min) and none ended clean, this process runs in SAFE MODE: core only, every
//! plugin treated as disabled (nothing is written to plugin state). The file is append-only;
//! past 1 MiB, once the streak is closed, it rotates by renaming and starting a new file.
//! Env: LILITH_CRASH_STREAK, LILITH_CRASH_WINDOW_SECS; LILITH_NO_SAFE_MODE=1 (the
//! `--no-safe-mode` flag) runs normally and is logged.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lilith_kernel::log::{self, Level, Value};

use crate::crashguard_records::starts;
pub use crate::crashguard_records::{verdict, Safe};

const TARGET: &str = "lilithd::crashguard";
const ROTATE_AT: u64 = 1 << 20;

/// This start's record, and the safe-mode verdict for the process.
#[derive(Debug, Clone)]
pub struct Guard {
    path: PathBuf,
    id: String,
    pub safe: Option<Safe>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn append(path: &Path, msg: &str, kv: &[(&str, &dyn Value)]) -> io::Result<()> {
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(
        f,
        "{}",
        log::line(SystemTime::now(), Level::Info, TARGET, msg, kv)
    )
}

fn env_val(env: &[(OsString, OsString)], key: &str) -> Option<String> {
    let v = env.iter().find(|(k, _)| k == key)?;
    Some(v.1.to_string_lossy().into_owned())
}

/// Read the streak, append this start's record, decide safe mode (logged once).
pub fn start(data: &Path, env: &[(OsString, OsString)]) -> Result<Guard, String> {
    let dir = data.join("run");
    fs::create_dir_all(&dir).map_err(|e| format!("crashguard: {e}"))?;
    let path = dir.join("boots.log");
    let text = fs::read_to_string(&path).unwrap_or_default();
    let num = |k, d| env_val(env, k).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (n, secs) = (
        num("LILITH_CRASH_STREAK", 3),
        num("LILITH_CRASH_WINDOW_SECS", 600),
    );
    let ms = now_ms();
    let found = verdict(&text, n as usize, Duration::from_secs(secs), ms);
    let open = starts(&text).last().is_some_and(|s| !s.2);
    if !open && fs::metadata(&path).map_or(0, |m| m.len()) > ROTATE_AT {
        let old = dir.join(format!("boots.{ms}.log"));
        fs::rename(&path, &old).map_err(|e| format!("crashguard rotate: {e}"))?;
    }
    let skip = env_val(env, "LILITH_NO_SAFE_MODE").is_some_and(|v| v == "1");
    let (id, pid, ver) = (
        format!("{ms}-{}", std::process::id()),
        std::process::id(),
        env!("CARGO_PKG_VERSION"),
    );
    let kv: [(&str, &dyn Value); 5] = [
        ("id", &id.as_str()),
        ("ms", &ms),
        ("version", &ver),
        ("pid", &pid),
        ("no_safe_mode", &skip),
    ];
    append(&path, "boot", &kv).map_err(|e| format!("crashguard: {e}"))?;
    if skip {
        log::emit(
            Level::Warn,
            TARGET,
            "safe mode skipped by --no-safe-mode",
            &[("id", &id.as_str())],
        );
    }
    let safe = found.filter(|_| !skip);
    if let Some(s) = &safe {
        let kv: [(&str, &dyn Value); 2] = [("streak", &s.streak), ("since_ms", &s.since_ms)];
        log::emit(
            Level::Warn,
            TARGET,
            "safe mode on: plugins disabled for this process",
            &kv,
        );
    }
    Ok(Guard { path, id, safe })
}

impl Guard {
    /// Append the clean-shutdown record for this start (ends the streak).
    pub fn clean(&self) -> io::Result<()> {
        let ms = now_ms();
        append(
            &self.path,
            "clean",
            &[("id", &self.id.as_str()), ("ms", &ms)],
        )
    }

    /// Plugins this process runs: none in safe mode.
    pub fn filter<T>(&self, plugins: Vec<T>) -> Vec<T> {
        if self.safe.is_some() {
            Vec::new()
        } else {
            plugins
        }
    }
}
