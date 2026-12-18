//! Export: the whole tree into a NEW folder. Reads one snapshot, then writes files with
//! `create_new` under a folder made with `create_dir` (so nothing existing is touched).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use super::doc::Doc;
use super::load::load_all;
use super::{markdown, PortError, Portable};

/// The file text for a document: pretty JSON, fields in declaration order, nested object
/// keys sorted (serde_json's default map), trailing newline.
pub(super) fn file_text(d: &Doc) -> Result<String, PortError> {
    let s = serde_json::to_string_pretty(d).map_err(|e| PortError::Corrupt(e.to_string()))?;
    Ok(s + "\n")
}

pub(super) fn write_new(path: &Path, text: &str) -> Result<(), PortError> {
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(text.as_bytes())?;
    Ok(())
}

impl Portable {
    /// Write every node into `dest`, which must not exist (its parent must). Returns the
    /// number of nodes written. Deterministic: same tree, same bytes.
    pub fn export(&self, dest: &Path) -> Result<usize, PortError> {
        let docs = self.store.read(|c| Ok(load_all(c)))??;
        match fs::create_dir(dest) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(PortError::Exists(dest.to_path_buf()))
            }
            r => r?,
        }
        let mut sorted: Vec<&Doc> = docs.values().collect();
        sorted.sort_by_key(|d| d.path());
        for d in &sorted {
            let mut dir = dest.to_path_buf();
            for seg in d.parent.split('/').filter(|s| !s.is_empty()) {
                dir.push(seg);
                if !dir.is_dir() {
                    fs::create_dir(&dir)?;
                }
            }
            write_new(&dir.join(format!("{}.json", d.slug)), &file_text(d)?)?;
            write_new(&dir.join(format!("{}.md", d.slug)), &markdown(d))?;
        }
        Ok(sorted.len())
    }
}
