//! Idempotent writer: a missing file is created, an identical file is left alone
//! (unchanged), a differing file or a symlink is never touched (conflict). The only
//! process started is a local `git init -b main` with no remote. A [`KEEP`] file is written
//! once: when it exists (a build changed it) it is kept and reported unchanged.

use super::render::File;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Seed-only files: written when missing, never compared after.
pub const KEEP: &[&str] = &["Cargo.lock"];

/// What happened, per file and for git.
#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub dir: String,
    pub created: Vec<String>,
    pub unchanged: Vec<String>,
    pub conflict: Vec<String>,
    pub git: &'static str,
    pub next: Vec<String>,
}

#[derive(Debug)]
pub enum Error {
    /// Exists but is not a directory.
    Guard(String),
    /// A non-empty foreign directory without --yes: a human must confirm.
    NeedsYes(String),
    Io(PathBuf, io::Error),
}

fn io_err(p: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
    move |e| Error::Io(p.to_path_buf(), e)
}

/// Refuse a target we must not write into.
pub fn preflight(dir: &Path, yes: bool) -> Result<(), Error> {
    let Ok(meta) = dir.symlink_metadata() else {
        return Ok(());
    };
    if !meta.is_dir() {
        return Err(Error::Guard(format!(
            "{} exists and is not a directory",
            dir.display()
        )));
    }
    let empty = fs::read_dir(dir).map_err(io_err(dir))?.next().is_none();
    if !empty && !yes && !dir.join("lilith.toml").is_file() {
        return Err(Error::NeedsYes(format!(
            "{} is not empty and holds no lilith.toml; pass --yes to scaffold into it",
            dir.display()
        )));
    }
    Ok(())
}

/// True if any existing component of `rel` under `dir` is a symlink.
fn through_link(dir: &Path, rel: &str) -> bool {
    let mut p = dir.to_path_buf();
    rel.split('/').any(|c| {
        p.push(c);
        p.symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
    })
}

fn create(path: &Path, f: &File) -> Result<(), Error> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io_err(parent))?;
    }
    let mut o = OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, if f.exec { 0o755 } else { 0o644 });
    let mut h = o.open(path).map_err(io_err(path))?;
    h.write_all(f.text.as_bytes()).map_err(io_err(path))
}

/// Write `files` under `dir` (preflight first), then git init unless `git` is false.
pub fn apply(dir: &Path, files: &[File], yes: bool, git: bool) -> Result<Report, Error> {
    preflight(dir, yes)?;
    fs::create_dir_all(dir).map_err(io_err(dir))?;
    let mut r = Report {
        dir: dir.display().to_string(),
        ..Report::default()
    };
    for f in files {
        let path = dir.join(f.path);
        let rel = f.path.to_string();
        if through_link(dir, f.path) {
            r.conflict.push(rel);
            continue;
        }
        match fs::read(&path) {
            Ok(old) if old == f.text.as_bytes() || KEEP.contains(&f.path) => r.unchanged.push(rel),
            Ok(_) => r.conflict.push(rel),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                create(&path, f)?;
                r.created.push(rel);
            }
            Err(_) => r.conflict.push(rel),
        }
    }
    r.git = if !git {
        "skipped"
    } else if dir.join(".git").exists() {
        "existing"
    } else {
        git_init(dir)
    };
    Ok(r)
}

/// Local repository, default branch main, no remote, nothing pushed or published.
fn git_init(dir: &Path) -> &'static str {
    let ok = Command::new("git")
        .args(["init", "--quiet", "--initial-branch=main"])
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        "initialized"
    } else {
        "unavailable"
    }
}
