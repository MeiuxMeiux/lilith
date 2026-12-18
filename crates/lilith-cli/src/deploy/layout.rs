//! The deploy root on a box: `releases/<id>/` (binary + manifest.json, never replaced or
//! deleted), `current` (relative symlink to the live release, swapped by rename) and
//! `deploy.log` (append-only `<ms> switch <id>` / `<ms> failed <id>` lines, the history `back` reads).

use crate::contract::{Exit, Fail};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const TMP: &str = "current.lilith-tmp";

pub fn io(what: &str, p: &Path, e: std::io::Error) -> Fail {
    Fail::new(Exit::Internal, format!("{what} {}: {e}", p.display()))
}

/// Hex sha256 of a file, streamed.
pub fn sha256(p: &Path) -> std::io::Result<String> {
    let mut f = fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The live release id (`current` -> `releases/<id>`), if any.
pub fn current(root: &Path) -> Option<String> {
    let t = fs::read_link(root.join("current")).ok()?;
    t.file_name().map(|n| n.to_string_lossy().into_owned())
}

pub fn release_dir(root: &Path, id: &str) -> PathBuf {
    root.join("releases").join(id)
}

pub fn manifest(root: &Path, id: &str) -> Option<Value> {
    let s = fs::read_to_string(release_dir(root, id).join("manifest.json")).ok()?;
    serde_json::from_str(&s).ok()
}

/// The binary path and recorded sha of release `id`.
pub fn binary(root: &Path, id: &str) -> Option<(PathBuf, String)> {
    let m = manifest(root, id)?;
    let name = m["name"].as_str()?;
    let sha = m["sha256"].as_str()?.to_string();
    Some((release_dir(root, id).join(name), sha))
}

/// Every `switch` id in deploy.log, oldest first.
pub fn switches(root: &Path) -> Vec<String> {
    entries(root, "switch")
}

/// The ids of `<ms> <kind> <id>` lines in deploy.log, oldest first.
fn entries(root: &Path, kind: &str) -> Vec<String> {
    fs::read_to_string(root.join("deploy.log"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            (w.nth(1) == Some(kind)).then(|| w.next().map(str::to_string))?
        })
        .collect()
}

/// The release live before the current one went live; releases that failed health
/// (`failed` lines) are never a target, so `back` after an automatic rollback skips them.
pub fn previous(root: &Path) -> Option<String> {
    let cur = current(root)?;
    let (s, bad) = (switches(root), entries(root, "failed"));
    let at = s.iter().rposition(|i| *i == cur)?;
    s[..at]
        .iter()
        .rev()
        .find(|i| **i != cur && !bad.contains(i))
        .cloned()
}

/// Append `<ms> failed <id>`: that release failed health and is no rollback target.
pub fn mark_failed(root: &Path, id: &str, now_ms: u128) -> Result<(), Fail> {
    append(root, &format!("{now_ms} failed {id}"))
}

fn append(root: &Path, line: &str) -> Result<(), Fail> {
    let log = root.join("deploy.log");
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .map_err(|e| io("open", &log, e))?;
    writeln!(f, "{line}").map_err(|e| io("append", &log, e))
}

/// Point `current` at `id` atomically (symlink to a temp name, then rename) and log it.
pub fn switch(root: &Path, id: &str, now_ms: u128) -> Result<(), Fail> {
    let tmp = root.join(TMP);
    let target = Path::new("releases").join(id);
    std::os::unix::fs::symlink(&target, &tmp).map_err(|e| io("link", &tmp, e))?;
    fs::rename(&tmp, root.join("current")).map_err(|e| io("switch", &tmp, e))?;
    append(root, &format!("{now_ms} switch {id}"))
}

pub fn manifest_json(name: &str, sha: &str, from: &Path, at_ms: u128) -> Value {
    json!({"name": name, "sha256": sha, "from": from.display().to_string(), "at_ms": at_ms.to_string()})
}

pub fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}
