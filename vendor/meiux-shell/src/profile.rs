// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Where the app keeps its per-user state: Core's profile and the webview's
//! data folder. Names come from [`AppId`]; the build kind ([`Build`]) is the
//! app's compile-time stamp, passed in.
//!
//! Default, by build kind:
//! - official release: `<config_dir>/<release_profile>` ([`release_profile`]),
//!   webview at Tauri's default (`app_local_data_dir`).
//! - every other build (dev, agent/lane, unsigned installer from a branch):
//!   `<config_dir>/<dev_dir>` ([`dev_dir`]) with the `--profile-dir` layout
//!   (`<profile_leaf>` + `webview`), so it never opens the release profile by
//!   accident. Only the app's explicit opt-in ([`Build::opt_in`]) moves a
//!   non-release build onto the release profile.
//!
//! Override, in precedence order (first set wins):
//! 1. `--profile-dir <dir>` (or `=<dir>`), any build. `<dir>` must be absolute,
//!    is created if missing; profile `<dir>/<profile_leaf>`, webview `<dir>/webview`.
//!    For staging/parity runs on a scratch or copied profile; not a user workflow.
//! 2. `<PREFIX>_PROFILE_DIR=<dir>` ([`AppId::profile_env`]), same layout, read
//!    only with the `test-profile` cargo feature in a debug build.
//! 3. The default above.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::AppId;

/// The release-safe command-line override.
pub const PROFILE_ARG: &str = "--profile-dir";

/// Stale-exe marker the Windows harness guards grep for (win-gnu-guard.sh,
/// win-gnu-stage.sh, run-wdio-windows.ps1, adopt/lane.ps1). Printed on the
/// startup profile line ([`startup_line`]) so it is a live runtime value, never
/// dead-stripped. Bump the suffix only with every guard site in the same change.
pub const GUARD_MARKER: &str = "profile-dir-guard/1";

/// The build kind the resolver sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Build {
    /// Official release build (the app's compile-time stamp).
    pub release: bool,
    /// A non-release build explicitly opted into the release profile.
    pub opt_in: bool,
}

/// The resolved locations. `webview: None` keeps Tauri's default. `source`
/// names what chose them, for the one startup log line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub user_data: PathBuf,
    pub webview: Option<PathBuf>,
    pub source: &'static str,
}

/// The release profile: `<config_dir>/<release_profile>`, one real path
/// component per `/`-separated part.
pub fn release_profile(id: &AppId, config_dir: &Path) -> PathBuf {
    id.release_profile.split('/').fold(config_dir.to_path_buf(), |dir, part| dir.join(part))
}

/// The `--profile-dir` value from the process arguments (`args[0]` is the
/// program and is skipped). A flag without a value is an error, not a no-op.
pub fn arg_value<I: IntoIterator<Item = OsString>>(args: I) -> Result<Option<OsString>, String> {
    let mut found = None;
    let mut args = args.into_iter().skip(1);
    while let Some(arg) = args.next() {
        if arg == PROFILE_ARG {
            found = Some(args.next().ok_or_else(|| format!("{PROFILE_ARG} needs a directory"))?);
        } else if let Some(rest) =
            arg.to_str().and_then(|a| a.strip_prefix(PROFILE_ARG)?.strip_prefix('='))
        {
            found = Some(OsString::from(rest));
        }
    }
    match found {
        Some(v) if v.is_empty() => Err(format!("{PROFILE_ARG} needs a directory")),
        other => Ok(other),
    }
}

/// Pure resolver: `arg` beats `env` beats the default. `release`
/// ([`release_profile`]) is the default only for a release or opted-in build,
/// else `<config_dir>/<dev_dir>`. Empty env = unset; a relative override is refused.
pub fn resolve_for(
    id: &AppId,
    arg: Option<&OsStr>,
    env: Option<&OsStr>,
    release: PathBuf,
    build: Build,
) -> Result<Profile, String> {
    let (value, source) = match (arg, env.filter(|v| !v.is_empty())) {
        (Some(a), _) => (a, PROFILE_ARG),
        (None, Some(e)) => (e, id.profile_env),
        (None, None) if build.release => {
            return Ok(Profile { user_data: release, webview: None, source: "default" })
        }
        (None, None) if build.opt_in => {
            return Ok(Profile { user_data: release, webview: None, source: id.opt_in_label })
        }
        (None, None) => return dev_dir(id, &release).map(|d| in_dir(id, &d, "dev default")),
    };
    let dir = Path::new(value);
    if !dir.is_absolute() {
        return Err(format!("{source} must be an absolute path, got {}", dir.display()));
    }
    Ok(in_dir(id, dir, source))
}

/// `<config_dir>/<dev_dir>` (the base [`release_profile`] got); never inside it.
pub fn dev_dir(id: &AppId, release: &Path) -> Result<PathBuf, String> {
    let base = release.ancestors().nth(id.release_profile.split('/').count());
    base.filter(|b| !b.as_os_str().is_empty())
        .map(|b| b.join(id.dev_dir))
        .ok_or_else(|| format!("no app data dir above {}", release.display()))
}

fn in_dir(id: &AppId, dir: &Path, source: &'static str) -> Profile {
    Profile { user_data: dir.join(id.profile_leaf), webview: Some(dir.join("webview")), source }
}

/// The one startup log line: `<log_tag>: profile <dir> (from <source>) [<GUARD_MARKER>]`.
pub fn startup_line(log_tag: &str, profile: &Profile) -> String {
    format!(
        "{log_tag}: profile {} (from {}) [{GUARD_MARKER}]",
        profile.user_data.display(),
        profile.source
    )
}

/// The env override as this build reads it: only with `test-profile` in a debug build.
pub fn override_value(id: &AppId) -> Option<OsString> {
    if cfg!(all(feature = "test-profile", debug_assertions)) {
        std::env::var_os(id.profile_env)
    } else {
        None
    }
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod tests;
