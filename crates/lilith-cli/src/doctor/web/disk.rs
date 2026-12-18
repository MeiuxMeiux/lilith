//! The ratchet write: a new file is create_new; an existing one is replaced via a temp
//! file + rename, its old bytes kept as the first free `.bak`, `.bak.1`, .. (never replaced).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

fn with_suffix(p: &Path, s: &str) -> PathBuf {
    let mut o = p.as_os_str().to_owned();
    o.push(s);
    PathBuf::from(o)
}

fn create_new(p: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = OpenOptions::new().write(true).create_new(true).open(p)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// Write `text` to `p`; returns the backup path when an old file was kept.
pub fn store(p: &Path, text: &str) -> std::io::Result<Option<PathBuf>> {
    if !p.exists() {
        return create_new(p, text.as_bytes()).map(|()| None);
    }
    let tmp = with_suffix(p, ".lilith-tmp");
    create_new(&tmp, text.as_bytes())?;
    let bak = std::iter::once(".bak".to_string())
        .chain((1u32..).map(|n| format!(".bak.{n}")))
        .map(|s| with_suffix(p, &s))
        .find(|b| b.symlink_metadata().is_err())
        .unwrap_or_else(|| with_suffix(p, ".bak"));
    create_new(&bak, &fs::read(p)?)?;
    fs::rename(&tmp, p)?;
    Ok(Some(bak))
}
