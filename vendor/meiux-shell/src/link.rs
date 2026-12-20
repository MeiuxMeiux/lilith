// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The one "meiux-open" rule: every link the OS
//! hands this process goes through [`deliver`]. Pure over its seams: the strict
//! parser (meiux-protocol `uri::parse`), the install registry (`launch.path`
//! per sibling), the spawner and the clock are all injected, so the shell wires
//! the real ones (U2b) and tests use a scratch root and a fake exe.

use std::{
    io,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

/// At most one link per window (plan 3.1); further links are dropped.
pub const LINK_EVERY: Duration = Duration::from_secs(1);

/// A link the strict parser accepted: the target app's short name (the host)
/// and the canonical re-serialization, the only spelling anyone acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub app: String,
    pub canonical: String,
}

/// Everything [`deliver`] needs from the outside world.
pub trait LinkEnv {
    /// Strict parse; `Err` carries the refusal kind (never the link text).
    fn parse(&self, raw: &str) -> Result<Target, &'static str>;
    /// The installed sibling's `launch.path`, if the registry lists one.
    fn launch_path(&self, app: &str) -> Option<PathBuf>;
    /// Start `exe` with exactly one argument, `link`.
    fn spawn(&mut self, exe: &Path, link: &str) -> io::Result<()>;
}

/// What happened to one link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivery {
    /// No `meiux:` element in argv (or more than one): nothing to do.
    NoLink,
    /// Over the rate limit (T2): dropped before parsing.
    Dropped,
    /// The parser refused it; carries the kind only (T9).
    Refused(&'static str),
    /// Own host: the caller handles it (plan 1.1).
    Local(Target),
    /// Foreign host: the sibling was started with the canonical link.
    Forwarded { app: String },
    /// Foreign host with no installed sibling: show this native notice.
    NotInstalled { app: String, notice: String },
    /// The sibling exe is listed but did not start.
    SpawnFailed { app: String },
}

/// The 1/s gate (plan 3.1, T2). Logs once per burst of drops.
#[derive(Debug, Default)]
pub struct RateGate {
    last: Option<Instant>,
    dropping: bool,
}

impl RateGate {
    /// True when a link at `now` may pass; records it.
    pub fn admit(&mut self, now: Instant) -> bool {
        if self.last.is_some_and(|last| now.saturating_duration_since(last) < LINK_EVERY) {
            if !self.dropping {
                tracing::warn!("meiux link dropped: rate limit");
            }
            self.dropping = true;
            return false;
        }
        self.last = Some(now);
        self.dropping = false;
        true
    }
}

/// T6: the one argv element that is a `meiux:` link. Every other argument is
/// ignored; two link elements act on neither (no guessing which one is real).
/// `argv[0]` (the exe) is never a candidate.
pub fn link_arg(argv: &[String]) -> Option<&str> {
    let is_link = |a: &&String| {
        a.split_once(':').is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case("meiux"))
    };
    let mut links = argv.iter().skip(1).filter(is_link);
    match (links.next(), links.next()) {
        (Some(one), None) => Some(one.as_str()),
        _ => None,
    }
}

/// Rule 3.2 for one process launch or single-instance hand-off: pick the link
/// out of `argv`, rate-limit, parse, then handle locally (`own` host), forward
/// to the installed sibling, or name the missing one.
pub fn deliver(
    argv: &[String],
    own: &str,
    env: &mut dyn LinkEnv,
    gate: &mut RateGate,
    now: Instant,
) -> Delivery {
    let Some(raw) = link_arg(argv) else { return Delivery::NoLink };
    if !gate.admit(now) {
        return Delivery::Dropped;
    }
    let target = match env.parse(raw) {
        Ok(target) => target,
        Err(kind) => {
            tracing::info!("meiux link refused: {kind}");
            return Delivery::Refused(kind);
        }
    };
    tracing::info!("meiux link for {}", target.app);
    if target.app == own {
        return Delivery::Local(target);
    }
    let app = target.app.clone();
    match env.launch_path(&app).filter(|exe| exe.is_file()) {
        None => Delivery::NotInstalled { notice: not_installed(&app), app },
        Some(exe) => match env.spawn(&exe, &target.canonical) {
            Ok(()) => Delivery::Forwarded { app },
            Err(err) => {
                tracing::warn!("meiux link forward to {app} failed: {err}");
                Delivery::SpawnFailed { app }
            }
        },
    }
}

/// "This link is for Vesper, which is not installed." (plan 3.2 step 3).
pub fn not_installed(app: &str) -> String {
    let mut chars = app.chars();
    let name: String =
        chars.next().map(|c| c.to_ascii_uppercase()).into_iter().chain(chars).collect();
    format!("This link is for {name}, which is not installed.")
}

/// The forward command: `exe` and the canonical link, nothing else (no shell,
/// no flags, T6/T11).
pub fn forward_command(exe: &Path, link: &str) -> Command {
    let mut cmd = Command::new(exe);
    cmd.arg(link);
    cmd
}

/// The real spawner half of a [`LinkEnv`]: start, then reap on a thread so a
/// Unix sibling never lingers as a zombie of this process.
pub fn spawn_forward(exe: &Path, link: &str) -> io::Result<()> {
    let mut child = forward_command(exe, link).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
