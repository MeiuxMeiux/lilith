// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Safe mode: a flag file in the profile (`safe-mode`) that the watchdog sets
//! after a second crash. While it is set the app should load no plugins, start
//! no sidecars and use its default skin; the shell only answers the questions
//! ([`SafeMode::plugins_allowed`] and friends), the app decides what to skip.
//! An app that leaves the service off is never in safe mode.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The flag's file name under the profile dir.
pub const FLAG_FILE: &str = "safe-mode";

/// Which look to load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skin {
    /// The user's chosen skin.
    User,
    /// The built-in default.
    Default,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeMode {
    flag: PathBuf,
    active: bool,
}

impl SafeMode {
    /// Read the flag. `enabled` false (the service is off) = never active.
    pub fn read(profile: &Path, enabled: bool) -> Self {
        let flag = profile.join(FLAG_FILE);
        let active = enabled && flag.is_file();
        Self { flag, active }
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn plugins_allowed(&self) -> bool {
        !self.active
    }

    pub fn sidecars_allowed(&self) -> bool {
        !self.active
    }

    pub fn skin(&self) -> Skin {
        if self.active {
            Skin::Default
        } else {
            Skin::User
        }
    }

    /// Set the flag (the watchdog's second crash).
    pub fn enter(profile: &Path, reason: &str) -> io::Result<()> {
        fs::create_dir_all(profile)?;
        fs::write(profile.join(FLAG_FILE), reason)
    }

    /// Clear the flag (the user leaves safe mode). Absent is fine.
    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_file(&self.flag) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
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
        Tmp(std::env::temp_dir().join(format!("meiux-safe-{tag}-{}", std::process::id())))
    }

    #[test]
    fn no_flag_means_normal_mode() {
        let t = tmp("none");
        let s = SafeMode::read(&t.0, true);
        assert!(!s.active() && s.plugins_allowed() && s.sidecars_allowed());
        assert_eq!(s.skin(), Skin::User);
    }

    #[test]
    fn the_flag_turns_off_plugins_sidecars_and_the_user_skin_until_cleared() {
        let t = tmp("set");
        SafeMode::enter(&t.0, "crashed twice").unwrap();
        let s = SafeMode::read(&t.0, true);
        assert!(s.active() && !s.plugins_allowed() && !s.sidecars_allowed());
        assert_eq!(s.skin(), Skin::Default);
        s.clear().unwrap();
        s.clear().unwrap();
        assert!(!SafeMode::read(&t.0, true).active());
    }

    #[test]
    fn a_service_left_off_ignores_the_flag() {
        let t = tmp("off");
        SafeMode::enter(&t.0, "x").unwrap();
        assert!(!SafeMode::read(&t.0, false).active());
    }
}
