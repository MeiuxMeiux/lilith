// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The shell's own log: `<profile>/logs/shell.log`, one line per entry,
//! rotated once to `shell.log.1` at a byte cap. Lines are stored as given;
//! redaction happens when a support report is built ([`super::support`]),
//! because only then does anything leave the machine.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Default rotation cap (1 MiB).
pub const DEFAULT_CAP: u64 = 1 << 20;

#[derive(Debug, Clone)]
pub struct ShellLog {
    path: PathBuf,
    cap: u64,
}

impl ShellLog {
    /// `profile/logs/shell.log`; the directory is created on first write.
    pub fn in_profile(profile: &Path) -> Self {
        Self::at(profile.join("logs").join("shell.log"), DEFAULT_CAP)
    }

    pub fn at(path: PathBuf, cap: u64) -> Self {
        Self { path, cap }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn rotated(&self) -> PathBuf {
        let mut name = self.path.as_os_str().to_owned();
        name.push(".1");
        PathBuf::from(name)
    }

    /// Append one line (newlines inside it become spaces).
    pub fn append(&self, line: &str) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let size = fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        if size >= self.cap {
            fs::rename(&self.path, self.rotated())?;
        }
        let flat = line.replace(['\r', '\n'], " ");
        let mut file = OpenOptions::new().create(true).append(true).open(&self.path)?;
        writeln!(file, "{flat}")
    }

    /// The last `max` lines across `shell.log.1` then `shell.log`, oldest first.
    /// Missing files read as empty.
    pub fn tail(&self, max: usize) -> Vec<String> {
        let mut lines = Vec::new();
        for path in [self.rotated(), self.path.clone()] {
            if let Ok(text) = fs::read_to_string(path) {
                lines.extend(text.lines().map(str::to_owned));
            }
        }
        let skip = lines.len().saturating_sub(max);
        lines.split_off(skip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn tmp(tag: &str) -> Tmp {
        Tmp(std::env::temp_dir().join(format!("meiux-log-{tag}-{}", std::process::id())))
    }

    #[test]
    fn appends_flattened_lines_and_tails_them() {
        let t = tmp("tail");
        let log = ShellLog::in_profile(&t.0);
        log.append("one").unwrap();
        log.append("two\nlines").unwrap();
        log.append("three").unwrap();
        assert_eq!(log.tail(2), ["two lines", "three"]);
        assert_eq!(log.tail(10).len(), 3);
    }

    #[test]
    fn rotates_once_at_the_cap_and_tails_across_both_files() {
        let t = tmp("rotate");
        let log = ShellLog::at(t.0.join("shell.log"), 8);
        log.append("aaaaaaaa").unwrap();
        log.append("bbbbbbbb").unwrap();
        log.append("cccccccc").unwrap();
        assert!(t.0.join("shell.log.1").exists());
        // The first file rotated away twice: only the last two survive.
        assert_eq!(log.tail(10), ["bbbbbbbb", "cccccccc"]);
    }

    #[test]
    fn a_missing_log_tails_empty() {
        let t = tmp("missing");
        assert!(ShellLog::in_profile(&t.0).tail(5).is_empty());
    }
}
