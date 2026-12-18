//! Install into a fresh temp root and check the disk: nothing outside the root, no
//! symlinks, a refusal leaves no file. Plus the process's peak RSS for the memory bound.
use std::path::Path;

use lilith_kernel::packs::{Installer, Reject, SCHEMA};
use lilith_skin::FontCatalog;
use lilith_store::Store;

fn installer(root: &Path, trusted: Vec<[u8; 32]>) -> Installer {
    let fonts = include_str!("../../../../ui/kit/fonts/fonts.toml");
    let require_trusted = !trusted.is_empty();
    let fonts = FontCatalog::from_toml(fonts).unwrap();
    Installer {
        root: root.to_path_buf(),
        trusted,
        require_trusted,
        fonts,
    }
}

/// Install into a fresh temp root and check the disk: (result, installed digest).
pub fn attempt(zip: &[u8], trusted: Vec<[u8; 32]>) -> Result<Result<String, Reject>, String> {
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let root = tmp.path().join("root");
    let store = Store::memory("packs").map_err(|e| e.to_string())?;
    store
        .write(|c| c.execute(SCHEMA, []))
        .map_err(|e| e.to_string())?;
    let out = installer(&root, trusted).install(&store, zip);
    for top in std::fs::read_dir(tmp.path()).map_err(|e| e.to_string())? {
        let name = top.map_err(|e| e.to_string())?.file_name();
        if name != "root" {
            return Err(format!("wrote outside the root: {name:?}"));
        }
    }
    let files = walk(&root)?;
    match &out {
        Err(e) if files > 0 => Err(format!("refused ({e}) but left {files} files")),
        Ok(row) if !Path::new(&row.dir).starts_with(&root) => Err(format!("dir {}", row.dir)),
        _ => Ok(out.map(|row| row.digest)),
    }
}

/// Regular files under `dir`; any symlink is an error.
pub fn walk(dir: &Path) -> Result<usize, String> {
    let (mut n, mut stack) = (0, vec![dir.to_path_buf()]);
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd {
            let p = e.map_err(|e| e.to_string())?.path();
            let t = std::fs::symlink_metadata(&p)
                .map_err(|e| e.to_string())?
                .file_type();
            if t.is_symlink() {
                return Err(format!("symlink made: {}", p.display()));
            }
            if t.is_dir() {
                stack.push(p)
            } else {
                n += 1
            }
        }
    }
    Ok(n)
}

pub fn peak_rss_kib() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = s
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .unwrap_or("VmHWM: 0 kB");
    line.split_whitespace()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}
