//! Disk side of `lilith add` / `lilith remove`: the dirty guard, the write (temp file +
//! rename, the old bytes kept as a `.bak` beside it) and the list of what stays on disk.
//! Nothing here deletes: a `.bak` never replaces an older one (`.bak.1`, `.bak.2`, ..).

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const TMP: &str = ".lilith-tmp";

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Why `files` may not be edited now, if anything: a temp file left by an interrupted
/// run, or uncommitted git changes to one of them (product inside a git work tree).
pub fn dirty(dir: &Path, files: &[&str]) -> Option<String> {
    if let Some(f) = files
        .iter()
        .find(|f| with_suffix(&dir.join(f), TMP).exists())
    {
        return Some(format!("{f}{TMP} is left from an interrupted run"));
    }
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["status", "--porcelain", "--"])
        .args(files)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let text = String::from_utf8_lossy(&out.stdout);
    let changed: Vec<&str> = text.lines().filter_map(|l| l.get(3..)).collect();
    (!changed.is_empty()).then(|| format!("uncommitted changes in {}", changed.join(", ")))
}

/// First free `<path>.bak`, `<path>.bak.1`, ..
fn free_bak(path: &Path) -> PathBuf {
    std::iter::once(".bak".to_string())
        .chain((1u32..).map(|n| format!(".bak.{n}")))
        .map(|s| with_suffix(path, &s))
        .find(|p| p.symlink_metadata().is_err())
        .unwrap_or_else(|| with_suffix(path, ".bak"))
}

/// Replace `path` with `text`: write `<path>.lilith-tmp` (create_new), copy the old
/// bytes to a fresh `.bak`, rename the temp over `path`. Returns the backup path.
pub fn replace(path: &Path, text: &str) -> io::Result<PathBuf> {
    let tmp = with_suffix(path, TMP);
    let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    let perms = fs::metadata(path)?.permissions();
    fs::set_permissions(&tmp, perms)?;
    let bak = free_bak(path);
    let old = fs::read(path)?;
    let mut b = OpenOptions::new().write(true).create_new(true).open(&bak)?;
    b.write_all(&old)?;
    b.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(bak)
}

/// Existing paths a removed plugin leaves on disk, relative to `dir`: its plugin dir,
/// its migrations dir and the product data dir. Reported, never touched.
pub fn stays(dir: &Path, id: &str, data: &str) -> Vec<String> {
    let mut out: Vec<String> = [
        format!("plugins/{id}"),
        format!("plugins/{id}/migrations"),
        data.to_string(),
    ]
    .into_iter()
    .filter(|rel| dir.join(rel).exists())
    .collect();
    out.dedup();
    out
}
