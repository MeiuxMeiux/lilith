// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! meiux-shell: the generic half of a Meiux Tauri desktop shell
//! (no app names). F1b holds the pure moves out of the first app: profile
//! resolution and its guard, the per-profile instance lock, the startup
//! refusal, navigation policy, the keychain store, bounded exit steps and the
//! Windows no-activate window. F1c adds the seam traits ([`App`],
//! [`CoreWiring`]) and the Tauri modules: window, Core gate and start, media
//! schemes, commands, dialogs, menu engine and gestures; [`run`] is the whole
//! Tauri app. Every app-specific string comes from [`AppId`].

mod app;
pub mod brand;
pub mod build;
pub mod commands;
pub mod core_gate;
pub mod core_start;
pub mod core_stop;
mod dialog;
pub mod gesture;
pub mod instance_lock;
pub mod link;
mod macros;
pub mod media;
pub mod menu;
pub mod nav;
pub mod opened;
pub mod profile;
pub mod secrets;
pub mod services;
mod shell;
pub mod singleton;
pub mod startup_refusal;
pub mod window;
pub mod window_noactivate;

pub use app::{App, CoreBase, CoreWiring, WindowSpec};
pub use shell::run;

// The `<PREFIX>_PROFILE_DIR` override (profile.rs) is for dev/test launches only.
// An app keeps its own copy of this guard for its own feature name.
#[cfg(all(feature = "test-profile", not(debug_assertions)))]
compile_error!("the test-profile feature (<PREFIX>_PROFILE_DIR) is for debug builds only");

// Dialogs answered from a queue (gesture/agent_picks.rs): agent-driven dev builds only.
#[cfg(all(feature = "agent-picks", not(debug_assertions)))]
compile_error!("the agent-picks feature (MEIUX_AGENT_PICKS) is for debug builds only");

/// Every name an app gives the shell. Full strings, not a prefix joined at run
/// time, so each one stays greppable and can be a `const`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppId {
    /// Bundle identifier (tauri.conf.json `identifier`).
    pub identifier: &'static str,
    /// Product name shown to the user (dialog titles).
    pub product: &'static str,
    /// Prefix of every stderr line (`<log_tag>: ...`) and exit thread name.
    pub log_tag: &'static str,
    /// The dev/test profile override variable (feature `test-profile`).
    pub profile_env: &'static str,
    /// Set to exactly `1` to skip the startup refusal dialog.
    pub noninteractive_env: &'static str,
    /// Leaf under an override or dev profile dir that holds the app's state.
    pub profile_leaf: &'static str,
    /// The release-default profile under the OS config dir, `/`-separated.
    pub release_profile: &'static str,
    /// The non-release default profile dir, directly under the OS config dir.
    pub dev_dir: &'static str,
    /// Source label when a non-release build opts into the release profile.
    pub opt_in_label: &'static str,
    /// OS keychain service name.
    pub keychain_service: &'static str,
    /// The page global that carries Core's address (F1c core_gate).
    pub core_global: &'static str,
    /// Query parameter carrying Core's start error to the init script (core_gate).
    pub core_error_param: &'static str,
    /// Query parameter carrying the address Core bound instead of the planned one.
    pub core_url_param: &'static str,
    /// Set to exactly `1` for the off-screen, never-activated test window (window.rs).
    pub offscreen_env: &'static str,
}

/// A fixture no real app uses: crate tests prove the shell takes every name from here.
#[cfg(test)]
pub(crate) const TEST_ID: AppId = AppId {
    identifier: "com.example.meiux-test",
    product: "Meiux Test",
    log_tag: "meiux-test",
    profile_env: "MEIUX_TEST_PROFILE_DIR",
    noninteractive_env: "MEIUX_TEST_NONINTERACTIVE",
    profile_leaf: "MeiuxTest",
    release_profile: "@meiux/test-app",
    dev_dir: "MeiuxTest-Dev",
    opt_in_label: "--use-release-profile",
    keychain_service: "com.example.meiux-test",
    core_global: "__MEIUX_TEST_CORE__",
    core_error_param: "meiux-test-core-error",
    core_url_param: "meiux-test-core-url",
    offscreen_env: "MEIUX_TEST_OFFSCREEN",
};
