//! Hearth (HEARTH-05): the tray runs lilithd as a child. [`supervisor`] spawns it,
//! catches the per-boot wizard token and setup link from its stdout (in memory only,
//! never logged or written), restarts it with backoff after a crash and stops it
//! cleanly on Quit. This file holds the plain parts: the launch, the backoff and the
//! stdout line parser.

pub mod apply;
pub mod autostart;
mod child;
pub mod rollback;
mod status;
pub mod supervisor;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_apply;
#[cfg(test)]
mod tests_versions;
pub mod tray;
mod tray_menu;
pub mod tray_ui;
pub mod versions;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use status::{Phase, Status};
pub use supervisor::Supervisor;

/// What to run: lilithd's path, its arguments, its working dir and its log file.
#[derive(Debug, Clone)]
pub struct Launch {
    pub exe: PathBuf,
    pub args: Vec<OsString>,
    pub cwd: PathBuf,
    /// lilithd's stderr (its JSON log) is appended here: the tray's "Logs folder".
    pub log: PathBuf,
}

/// Restart delays: `base` doubling up to `cap`; a run that lasted `stable` resets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    pub base: Duration,
    pub cap: Duration,
    pub stable: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Backoff {
            base: Duration::from_secs(1),
            cap: Duration::from_secs(30),
            stable: Duration::from_secs(60),
        }
    }
}

impl Backoff {
    /// The wait before restart number `n` (0-based count of quick crashes in a row).
    pub fn delay(&self, n: u32) -> Duration {
        let d = self.base.saturating_mul(1u32 << n.min(16));
        d.min(self.cap)
    }
}

/// One stdout line from lilithd, as the tray reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// `lilithd: hearth-token <64 hex>` (HEARTH-02, only with `--hearth`).
    Token(String),
    /// The owner setup link (`http://localhost:<port>/admin/setup#<token>`).
    Setup(String),
    Other,
}

/// Reads one stdout line; anything not exactly a token or a setup link is `Other`.
pub fn parse_line(line: &str) -> Line {
    let t = line.trim();
    if let Some(hex) = t.strip_prefix("lilithd: hearth-token ") {
        let ok = hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit());
        return if ok {
            Line::Token(hex.to_owned())
        } else {
            Line::Other
        };
    }
    let link_ok = t.starts_with("http://localhost:")
        && t.split_once("/admin/setup#").is_some_and(|(_, f)| {
            !f.is_empty()
                && f.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        });
    if link_ok {
        Line::Setup(t.to_owned())
    } else {
        Line::Other
    }
}

/// lilithd's command line for the tray: loopback only, the admin UI and web assets
/// shipped beside the app (`dir`), `--hearth` so a fresh site opens the wizard gate.
pub fn launch(exe: &Path, dir: &Path, toml: &Path, port: u16) -> Launch {
    let site = toml.parent().unwrap_or(dir).to_path_buf();
    let listen = format!("127.0.0.1:{port}");
    let ui = dir.join("ui").join("admin").join("shell").join("dist");
    let args = [
        toml.as_os_str(),
        listen.as_ref(),
        ui.as_os_str(),
        dir.as_os_str(),
    ];
    let flags = ["--config", "--listen", "--ui", "--web"];
    let mut v: Vec<OsString> = Vec::new();
    for (f, a) in flags.iter().zip(args) {
        v.extend([OsString::from(f), a.to_os_string()]);
    }
    v.push("--hearth".into());
    let log = site.join("logs").join("lilithd.log");
    Launch {
        exe: exe.into(),
        args: v,
        cwd: site,
        log,
    }
}

/// The site's loopback port: kept in `file` so the address stays the same across
/// launches (cookies and passkeys stay valid); a free one is picked on first run.
pub fn port_file(file: &Path) -> std::io::Result<u16> {
    if let Some(p) = std::fs::read_to_string(file)
        .ok()
        .and_then(|s| s.trim().parse().ok())
    {
        return Ok(p);
    }
    let port = std::net::TcpListener::bind(("127.0.0.1", 0))?
        .local_addr()?
        .port();
    std::fs::write(file, port.to_string())?;
    Ok(port)
}
