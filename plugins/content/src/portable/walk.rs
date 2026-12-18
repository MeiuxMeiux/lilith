//! The import folder walk. Only plain folders and files whose names are slugs (plus
//! `.json` / `.md`) are accepted; symlinks, other names and oversize files are refused
//! and ignored. Each file is opened and checked to be the same inode that was inspected,
//! so a swap to a symlink between check and open is caught. Caps bound the whole walk.

use std::fs::{self, File, Metadata};
use std::io::Read;
use std::path::Path;

use super::{is_slug, PortError, Refused, MAX_DIRS, MAX_FILE, MAX_FILES, MAX_TOTAL};

/// One node file: its slug path (no extension) and its bytes.
pub(super) struct Found {
    pub path: String,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
struct Walk {
    found: Vec<Found>,
    refused: Vec<Refused>,
    total: u64,
}

impl Walk {
    fn refuse(&mut self, path: &str, reason: &str) {
        let (path, reason) = (path.to_string(), reason.to_string());
        self.refused.push(Refused { path, reason });
    }
}

/// Walk `root` (a plain folder, not a symlink).
pub(super) fn walk(root: &Path) -> Result<(Vec<Found>, Vec<Refused>), PortError> {
    let m = fs::symlink_metadata(root)?;
    if !m.is_dir() {
        return Err(PortError::NotAFolder(root.to_path_buf()));
    }
    let mut w = Walk::default();
    dir(root, "", 0, &mut w)?;
    Ok((w.found, w.refused))
}

fn rel(prefix: &str, name: &str) -> String {
    super::doc::join(prefix, name)
}

fn dir(at: &Path, prefix: &str, depth: usize, w: &mut Walk) -> Result<(), PortError> {
    let mut entries: Vec<_> = fs::read_dir(at)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let Some(name) = e.file_name().to_str().map(str::to_string) else {
            w.refuse(
                &rel(prefix, &e.file_name().to_string_lossy()),
                "name is not UTF-8",
            );
            continue;
        };
        let shown = rel(prefix, &name);
        let m = fs::symlink_metadata(e.path())?;
        if m.file_type().is_symlink() {
            w.refuse(&shown, "symlink");
        } else if m.is_dir() {
            if !is_slug(&name) {
                w.refuse(&shown, "folder name is not a slug");
            } else if depth + 1 >= MAX_DIRS {
                w.refuse(&shown, "folder nesting too deep");
            } else {
                dir(&e.path(), &shown, depth + 1, w)?;
            }
        } else if !m.is_file() {
            w.refuse(&shown, "not a plain file");
        } else {
            file(&e.path(), prefix, &name, &m, w)?;
        }
    }
    Ok(())
}

fn file(p: &Path, prefix: &str, name: &str, m: &Metadata, w: &mut Walk) -> Result<(), PortError> {
    let shown = rel(prefix, name);
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    if !is_slug(stem) || !matches!(ext, "json" | "md") {
        w.refuse(&shown, "not a node file (<slug>.json or <slug>.md)");
        return Ok(());
    }
    if ext == "md" {
        return Ok(()); // derived rendering, never read back
    }
    if m.len() > MAX_FILE {
        w.refuse(&shown, "file over the size cap");
        return Ok(());
    }
    if w.found.len() >= MAX_FILES {
        return Err(PortError::TooLarge("too many node files"));
    }
    let f = File::open(p)?;
    if !same_file(&f.metadata()?, m) {
        w.refuse(&shown, "file changed while importing");
        return Ok(());
    }
    let mut bytes = Vec::new();
    f.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE {
        w.refuse(&shown, "file over the size cap");
        return Ok(());
    }
    w.total += bytes.len() as u64;
    if w.total > MAX_TOTAL {
        return Err(PortError::TooLarge("total size"));
    }
    w.found.push(Found {
        path: rel(prefix, stem),
        bytes,
    });
    Ok(())
}

#[cfg(unix)]
fn same_file(a: &Metadata, b: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.is_file() && (a.dev(), a.ino()) == (b.dev(), b.ino())
}

#[cfg(not(unix))]
fn same_file(a: &Metadata, _b: &Metadata) -> bool {
    a.is_file()
}
