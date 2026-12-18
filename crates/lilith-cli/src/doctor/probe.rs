//! What doctor may ask of the machine, behind a trait so tests inject fakes. There is
//! deliberately no "read any file" method: the only file doctor reads is the toolchain
//! pin, and secret files (vault.master) are only ever `stat`ed for their mode.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub trait Probe {
    /// Text of `<repo>/rust-toolchain.toml`, if present.
    fn toolchain_file(&self) -> Option<String>;
    /// First stdout line of `prog args..`, `None` if it is missing or fails.
    fn run(&self, prog: &str, args: &[&str]) -> Option<String>;
    /// Whole stdout of `prog args..` (multi-line answers such as `rustup target list`).
    fn run_all(&self, prog: &str, args: &[&str]) -> Option<String>;
    /// Free bytes on the filesystem holding `path` (nearest existing ancestor).
    fn free_bytes(&self, path: &Path) -> Option<u64>;
    /// Permission bits of `path` (stat only, never opened), `None` if it is absent.
    fn mode(&self, path: &Path) -> Option<u32>;
    /// `std::env::consts::OS` on the real machine.
    fn os(&self) -> &str;
}

/// The real machine: subprocesses with null stdin, `df` for free space, stat for modes.
#[derive(Debug)]
pub struct Real {
    pub repo: PathBuf,
}

fn output(prog: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

impl Probe for Real {
    fn toolchain_file(&self) -> Option<String> {
        std::fs::read_to_string(self.repo.join("rust-toolchain.toml")).ok()
    }

    fn run(&self, prog: &str, args: &[&str]) -> Option<String> {
        let all = output(prog, args)?;
        Some(all.lines().next().unwrap_or("").trim().to_string())
    }

    fn run_all(&self, prog: &str, args: &[&str]) -> Option<String> {
        output(prog, args)
    }

    fn free_bytes(&self, path: &Path) -> Option<u64> {
        let at = path.ancestors().find(|p| p.exists())?;
        let text = output("df", &["-Pk", at.to_str()?])?;
        let avail_kb: u64 = text
            .lines()
            .nth(1)?
            .split_whitespace()
            .nth(3)?
            .parse()
            .ok()?;
        Some(avail_kb * 1024)
    }

    #[cfg(unix)]
    fn mode(&self, path: &Path) -> Option<u32> {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::symlink_metadata(path).ok()?;
        Some(m.permissions().mode() & 0o7777)
    }

    #[cfg(not(unix))]
    fn mode(&self, path: &Path) -> Option<u32> {
        std::fs::symlink_metadata(path).ok().map(|_| 0o700)
    }

    fn os(&self) -> &str {
        std::env::consts::OS
    }
}
