//! Card folder loader. Reads one flat folder: only regular files (never symlinks,
//! never subfolders) whose names are safe `<ID>.md`; names are never joined from file
//! content. Each file is size-checked from metadata before reading, then capped again.

use std::fs;
use std::io::Read;
use std::path::Path;

use crate::card::{self, Card, Refusal, MAX_BYTES};

/// Most entries looked at in one folder.
pub const MAX_FILES: usize = 2000;

/// A file that was skipped, by (lossy) name, with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub name: String,
    pub why: Refusal,
}

/// Cards parsed from `dir`, plus every refused file. Sorted by id / name.
pub fn load_dir(dir: &Path) -> std::io::Result<(Vec<Card>, Vec<Skipped>)> {
    let (mut cards, mut skipped) = (Vec::new(), Vec::new());
    for entry in fs::read_dir(dir)?.take(MAX_FILES) {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".md") {
            continue;
        }
        let skip = |why| Skipped {
            name: name.clone(),
            why,
        };
        // file_type() does not follow symlinks: a link is never a regular file here.
        if !entry.file_type()?.is_file() || card::id_from_name(&name).is_none() {
            skipped.push(skip(Refusal::BadName));
            continue;
        }
        if entry.metadata()?.len() > MAX_BYTES as u64 {
            skipped.push(skip(Refusal::TooBig));
            continue;
        }
        let mut buf = Vec::new();
        fs::File::open(entry.path())?
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut buf)?;
        match card::parse(&name, &buf) {
            Ok(c) => cards.push(c),
            Err(why) => skipped.push(skip(why)),
        }
    }
    cards.sort_by(|a, b| a.id.cmp(&b.id));
    skipped.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((cards, skipped))
}
