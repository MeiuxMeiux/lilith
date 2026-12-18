//! Read a pack archive fully into memory, refusing anything that could escape or explode.
//! Declared sizes are checked first and actual bytes are read through a hard limit.

use std::collections::BTreeSet;
use std::io::{Cursor, Read};

use super::Reject;

/// Largest archive accepted (bytes as uploaded).
pub const MAX_ARCHIVE: usize = 8 * 1024 * 1024;
/// Largest single file once inflated.
pub const MAX_FILE: u64 = 1024 * 1024;
/// Largest sum of inflated files.
pub const MAX_TOTAL: u64 = 16 * 1024 * 1024;
/// Most entries (files and directories).
pub const MAX_FILES: usize = 512;
/// Highest inflated/compressed ratio for any entry larger than [`RATIO_FLOOR`].
pub const MAX_RATIO: u64 = 50;
const RATIO_FLOOR: u64 = 4096;

/// One file from the archive: a pack-relative `/` name and its bytes.
#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Pack-relative names only: no absolute, drive, backslash, NUL, `.` or `..` segment.
pub fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('/')
        && !name.contains(['\\', '\0', ':'])
        && name
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

fn ratio_ok(size: u64, packed: u64) -> bool {
    size <= RATIO_FLOOR || size <= packed.max(1).saturating_mul(MAX_RATIO)
}

/// Every file entry, in archive order. Directory entries are checked then skipped.
pub fn read(archive: &[u8]) -> Result<Vec<Entry>, Reject> {
    if archive.len() > MAX_ARCHIVE {
        return Err(Reject::TotalTooLarge);
    }
    let zerr = |e: zip::result::ZipError| Reject::Zip(e.to_string());
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).map_err(zerr)?;
    if zip.len() > MAX_FILES {
        return Err(Reject::TooManyFiles);
    }
    if zip.has_duplicate_names() {
        // zip keeps only the last of same-named entries; refuse rather than pick one.
        return Err(Reject::Duplicate(
            "same name twice in central directory".into(),
        ));
    }
    let (mut out, mut seen, mut total) = (Vec::new(), BTreeSet::new(), 0u64);
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(zerr)?;
        let raw = f
            .name()
            .map_err(|_| Reject::Traversal("non-utf8 name".into()))?
            .to_string();
        let dir = raw.ends_with('/');
        let name = raw.trim_end_matches('/').to_string();
        if !safe_name(&name) || f.enclosed_name().is_none() {
            return Err(Reject::Traversal(raw));
        }
        if f.is_symlink() {
            return Err(Reject::Symlink(name));
        }
        if !seen.insert(name.clone()) {
            return Err(Reject::Duplicate(name));
        }
        if dir || f.is_dir() {
            continue;
        }
        let packed = f.compressed_size();
        if f.size() > MAX_FILE {
            return Err(Reject::FileTooLarge(name));
        }
        if !ratio_ok(f.size(), packed) {
            return Err(Reject::Ratio(name));
        }
        let mut bytes = Vec::new();
        (&mut f)
            .take(MAX_FILE + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| Reject::Zip(format!("{name}: {e}")))?;
        let got = bytes.len() as u64;
        if got > MAX_FILE {
            return Err(Reject::FileTooLarge(name));
        }
        if !ratio_ok(got, packed) {
            return Err(Reject::Ratio(name));
        }
        total += got;
        if total > MAX_TOTAL {
            return Err(Reject::TotalTooLarge);
        }
        out.push(Entry { name, bytes });
    }
    Ok(out)
}
