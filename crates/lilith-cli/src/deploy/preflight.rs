//! Deploy preflight (lessons: a root-owned data file stopped a deploy half done; a service
//! ran a different binary than the one shipped). Reads metadata only; writes nothing.

use super::layout::{self, TMP};
use crate::doctor::Check;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// Owner lookup, swappable so a test can fake a root-owned file.
pub type Owner<'a> = &'a dyn Fn(&Path, &fs::Metadata) -> u32;

pub fn real_owner(_: &Path, m: &fs::Metadata) -> u32 {
    m.uid()
}

/// The running user's uid (owner of /proc/self), no libc needed.
pub fn my_uid() -> u32 {
    fs::metadata("/proc/self").map_or(u32::MAX, |m| m.uid())
}

const SHOW: usize = 10;

pub fn run(root: &Path, bin: Option<&Path>, uid: u32, owner: Owner) -> Vec<Check> {
    let mut out = Vec::new();
    if let Some(b) = bin {
        out.push(fetch(b));
    }
    match fs::symlink_metadata(root) {
        Ok(m) if m.is_dir() => out.push(Check::pass(
            "root",
            format!("{} is a directory", root.display()),
        )),
        _ => {
            out.push(Check::fail(
                "root",
                format!("{} is missing or not a directory", root.display()),
                format!(
                    "create it owned by uid {uid}: install -d -o {uid} {}",
                    root.display()
                ),
            ));
            return out;
        }
    }
    out.push(ownership(root, uid, owner));
    out.push(match fs::symlink_metadata(root.join(TMP)) {
        Ok(_) => Check::fail(
            "leftover",
            format!("{TMP} exists: an earlier switch stopped half done"),
            "look at it, then move it aside by hand (nothing is deleted for you)",
        ),
        Err(_) => Check::pass("leftover", "no half-done switch"),
    });
    out.push(drift(root));
    out
}

fn fetch(b: &Path) -> Check {
    match fs::metadata(b)
        .map(|m| m.is_file())
        .and_then(|f| fs::File::open(b).map(|_| f))
    {
        Ok(true) => Check::pass("fetch", format!("{} is a readable file", b.display())),
        Ok(false) => Check::fail(
            "fetch",
            format!("{} is not a file", b.display()),
            "point --bin at the built binary",
        ),
        Err(e) => Check::fail(
            "fetch",
            format!("{}: {e}", b.display()),
            "copy the binary to the box first and check its mode",
        ),
    }
}

/// Every entry under root (symlinks not followed) owned by `uid`.
fn ownership(root: &Path, uid: u32, owner: Owner) -> Check {
    let mut bad = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    let mut seen = 0usize;
    while let Some(p) = stack.pop() {
        let Ok(m) = fs::symlink_metadata(&p) else {
            continue;
        };
        seen += 1;
        let o = owner(&p, &m);
        if o != uid {
            bad.push(format!("{} (uid {o})", p.display()));
        }
        if m.is_dir() {
            if let Ok(rd) = fs::read_dir(&p) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        }
    }
    if bad.is_empty() {
        return Check::pass("ownership", format!("{seen} entries owned by uid {uid}"));
    }
    bad.sort();
    let n = bad.len();
    bad.truncate(SHOW);
    Check::fail(
        "ownership",
        format!("{n} entr(ies) not owned by uid {uid}: {}", bad.join(", ")),
        format!(
            "chown -R {uid} {} (a owner box on a real host)",
            root.display()
        ),
    )
}

/// The live release's binary still hashes to its manifest.
fn drift(root: &Path) -> Check {
    let Some(id) = layout::current(root) else {
        return Check::pass("drift", "no live release yet");
    };
    match layout::binary(root, &id) {
        None => Check::fail(
            "drift",
            format!("release {id} has no readable manifest"),
            "inspect releases/ by hand",
        ),
        Some((p, want)) => match layout::sha256(&p) {
            Ok(got) if got == want => {
                Check::pass("drift", format!("live {id} matches its manifest"))
            }
            Ok(got) => Check::fail(
                "drift",
                format!("live {id} binary hashes {got}, manifest says {want}"),
                "someone replaced the live binary; ship a fresh release",
            ),
            Err(e) => Check::fail(
                "drift",
                format!("{}: {e}", p.display()),
                "inspect the live release",
            ),
        },
    }
}

#[cfg(test)]
#[path = "preflight_tests.rs"]
mod tests;
