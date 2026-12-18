//! Every name Lilith gives meiux-shell. Changing one later moves a profile
//! path, an env var, a keychain service or a log prefix users already have.

use meiux_shell::services::Services;
use meiux_shell::{AppId, WindowSpec};

/// brand/brand.json through meiux_shell::brand (build.rs): PRODUCT, TITLE, HOST_BG.
mod brand {
    include!(concat!(env!("OUT_DIR"), "/brand.rs"));
}

pub const ID: AppId = AppId {
    identifier: "dev.lilith.client",
    product: brand::PRODUCT,
    log_tag: "lilith",
    profile_env: "LILITH_PROFILE_DIR",
    noninteractive_env: "LILITH_NONINTERACTIVE",
    profile_leaf: "Lilith",
    release_profile: "Lilith",
    dev_dir: "Lilith-Dev",
    opt_in_label: "LILITH_USE_RELEASE_PROFILE",
    keychain_service: "dev.lilith.client",
    core_global: "__LILITH_CORE__",
    core_error_param: "lilith-core-error",
    core_url_param: "lilith-core-url",
    offscreen_env: "LILITH_TEST_OFFSCREEN",
};

pub const WINDOW: WindowSpec = WindowSpec {
    title: brand::TITLE,
    host_bg: brand::HOST_BG,
};

/// Shown under a dragged file (Windows refuses a drag without an image).
pub const DRAG_ICON: &[u8] = include_bytes!("../icons/drag.png");

/// F1f runtime services (meiux_shell::services), read by meiux_shell::run:
/// - log: `<profile>/logs/shell.log`, rotated at 1 MiB (start, Core error, exit).
/// - support: the redacted JSON bundle (facts + log tail) behind the
///   `support_bundle` command; [`redact`] runs over every string in it.
/// - watchdog: run as a supervisor, relaunch once after a crash, and on a second
///   crash write `<profile>/safe-mode`. Off until tried on Windows.
/// - safe_mode: honour `<profile>/safe-mode` (the watchdog's flag, or created by
///   hand): no plugins, no sidecars, default skin. Off: this app has neither.
pub const SERVICES: Services = Services {
    log: true,
    support: Some(redact),
    watchdog: false,
    safe_mode: false,
};

/// The support bundle's redaction: home paths and URL query strings (redact.rs).
pub fn redact(text: &str) -> String {
    crate::redact::redact(text)
}

/// Official release build: `LILITH_BUILD_KIND=release` at compile time.
pub fn release_build() -> bool {
    option_env!("LILITH_BUILD_KIND") == Some("release")
}
