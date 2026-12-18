//! Import plan: one chosen source per track key. Several files can name the same track
//! (`Album/Song.wav` beside `Album/Song.mp3`); the best kind wins, ties go to the
//! smaller path, so the choice is stable across reruns and never depends on walk order.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use super::{sniff_audio, AudioError, AudioKind, AudioResult, SNIFF_BYTES};

/// One audio file offered to the import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Track key: the path under the import root, forward slashes, no extension.
    pub key: String,
    pub kind: AudioKind,
    pub path: PathBuf,
}

/// A candidate that lost to a better source for the same key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dup {
    pub key: String,
    pub kept: PathBuf,
    pub dropped: PathBuf,
}

/// The chosen sources (sorted by key) and every duplicate that was set aside.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub chosen: Vec<Candidate>,
    pub dups: Vec<Dup>,
}

/// Type the file at `path` (under `root`) by its first bytes and derive its track key.
pub fn candidate(root: &Path, path: &Path) -> AudioResult<Candidate> {
    let mut head = Vec::with_capacity(SNIFF_BYTES);
    std::fs::File::open(path)?
        .take(SNIFF_BYTES as u64)
        .read_to_end(&mut head)?;
    let kind = sniff_audio(&head)?;
    let rel = path
        .strip_prefix(root)
        .map_err(|_| AudioError::BadKey(path.display().to_string()))?;
    Ok(Candidate {
        key: key_of(rel)?,
        kind,
        path: path.to_path_buf(),
    })
}

fn key_of(rel: &Path) -> AudioResult<String> {
    let bad = || AudioError::BadKey(rel.display().to_string());
    let mut parts = Vec::new();
    for c in rel.with_extension("").components() {
        match c {
            Component::Normal(s) => parts.push(s.to_str().ok_or_else(bad)?.to_owned()),
            _ => return Err(bad()),
        }
    }
    if parts.is_empty() {
        return Err(bad());
    }
    Ok(parts.join("/"))
}

/// Pick one source per key. An empty input is [`AudioError::NoSources`].
pub fn plan(cands: impl IntoIterator<Item = Candidate>) -> AudioResult<Plan> {
    let mut by_key: BTreeMap<String, Vec<Candidate>> = BTreeMap::new();
    for c in cands {
        by_key.entry(c.key.clone()).or_default().push(c);
    }
    if by_key.is_empty() {
        return Err(AudioError::NoSources);
    }
    let mut out = Plan::default();
    for (key, mut group) in by_key {
        group.sort_by(|a, b| (a.kind.rank(), &a.path).cmp(&(b.kind.rank(), &b.path)));
        let mut it = group.into_iter();
        let Some(kept) = it.next() else { continue };
        out.dups.extend(it.map(|d| Dup {
            key: key.clone(),
            kept: kept.path.clone(),
            dropped: d.path,
        }));
        out.chosen.push(kept);
    }
    Ok(out)
}
