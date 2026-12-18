//! One Lighthouse run (BETA-WEB-01). The pinned CLI lives in tools/lighthouse (pnpm, dev only).
//! Heavy and serialised: `nb` build slot (skipped when already inside one, nb refuses to nest),
//! `flock` on one lock so only one Lighthouse runs at a time, `prlimit --core=1` always.
//! Chrome: $CHROME_PATH, else Playwright's cached headless shell (full Chromium --headless=new
//! aborts the document under the performance/best-practices passes on WSL). Never Electron.
//! Everything lands in a NEW temp dir of ours (TMPDIR and cwd for Chrome, profile pinned to
//! PROFILE inside it by tools/lighthouse/run.mjs: stock chrome-launcher on WSL strays into
//! %LOCALAPPDATA% and the cwd); afterwards we remove only what we or Chrome created there
//! (report, the PROFILE subtree, crash dumps, Singleton*), then the emptied dirs; anything
//! unexpected is kept and named.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub const FIX: &str = "cd tools/lighthouse && pnpm install --ignore-scripts; set CHROME_PATH or \
cache Playwright's chromium headless shell; keep the server up";
const LOCK: &str = "/tmp/lilith-lighthouse.lock";
const PROFILE: &str = "lilith-lh-profile";

fn tool_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/lighthouse")
}

fn chrome() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("CHROME_PATH") {
        return Ok(p.into());
    }
    let home = std::env::var_os("HOME").ok_or("HOME unset")?;
    let cache = Path::new(&home).join(".cache/ms-playwright");
    let mut shells: Vec<PathBuf> = fs::read_dir(&cache)
        .map_err(|e| format!("{}: {e}", cache.display()))?
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("chromium_headless_shell-")
        })
        .map(|e| {
            e.path()
                .join("chrome-headless-shell-linux64/chrome-headless-shell")
        })
        .filter(|p| p.is_file())
        .collect();
    shells.sort();
    shells
        .pop()
        .ok_or_else(|| format!("no chromium headless shell under {}", cache.display()))
}

/// Our own NEW temp dir (create_dir refuses an existing one).
fn scratch() -> Result<PathBuf, String> {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let d = std::env::temp_dir().join(format!("lilith-lighthouse-{}-{n}", std::process::id()));
    fs::create_dir(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    Ok(d)
}

fn ours(p: &Path) -> bool {
    let n = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    n == "report.json"
        || n.ends_with(".dmp")
        || n.starts_with("core")
        || n.starts_with("Singleton")
        || p.components().any(|c| {
            matches!(
                c.as_os_str().to_str(),
                Some("Crashpad" | "Crash Reports" | PROFILE)
            )
        })
}

/// Remove what we made under `d` (never following symlinks out), then emptied dirs.
/// Returns the paths left behind.
pub fn tidy(d: &Path) -> Vec<PathBuf> {
    let mut kept = Vec::new();
    let Ok(rd) = fs::read_dir(d) else {
        return vec![d.into()];
    };
    for e in rd.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => kept.extend(tidy(&p)),
            _ if ours(&p) => {
                if fs::remove_file(&p).is_err() {
                    kept.push(p)
                }
            }
            _ => kept.push(p),
        }
    }
    if kept.is_empty() && fs::remove_dir(d).is_err() {
        kept.push(d.into());
    }
    kept
}

/// Run Lighthouse (mobile, 4 categories) on `url`; returns the parsed JSON report.
pub fn audit(url: &str) -> Result<Value, String> {
    let tool = tool_dir();
    let cli = tool.join("run.mjs");
    if !tool.join("node_modules/lighthouse").is_dir() {
        return Err(format!("{} not installed", tool.display()));
    }
    let chrome = chrome()?;
    let dir = scratch()?;
    let report = dir.join("report.json");
    let mut argv: Vec<String> = Vec::new();
    if std::env::var_os("NB_HELD").is_none() {
        argv.push("nb".into());
    }
    argv.extend(["flock", LOCK, "prlimit", "--core=1", "--", "node"].map(String::from));
    argv.push(cli.display().to_string());
    argv.push(url.into());
    argv.push(report.display().to_string());
    argv.push(dir.join(PROFILE).display().to_string());
    let st = Command::new(&argv[0])
        .args(&argv[1..])
        .current_dir(&dir)
        .env("TMPDIR", &dir)
        .env("CHROME_PATH", &chrome)
        .status();
    let got = fs::read_to_string(&report);
    let kept = tidy(&dir);
    if !kept.is_empty() {
        eprintln!("lighthouse: kept (not ours to remove): {kept:?}");
    }
    match st {
        Err(e) => return Err(format!("{}: {e}", argv[0])),
        Ok(s) if !s.success() => return Err(format!("lighthouse on {url} exited {s}")),
        _ => {}
    }
    let t = got.map_err(|e| format!("no report: {e}"))?;
    serde_json::from_str(&t).map_err(|e| format!("report is not JSON: {e}"))
}
