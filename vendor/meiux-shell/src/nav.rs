// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Navigation and link policy, after apps/shell/electron/main/navigation-policy.ts
//! (pure, no Tauri types, so it unit-tests on its own).

use url::Url;

/// Only https leaves through the OS browser: file:, UNC and OS protocol
/// handlers (ms-msdt:, search-ms:, ...) run native code on Windows.
pub fn external_url_allowed(url: &str) -> bool {
    Url::parse(url).map(|u| u.scheme() == "https").unwrap_or(false)
}

/// The window only ever shows the bundled renderer. Electron compared the
/// target with the current document; a Tauri `on_navigation` callback has no
/// current URL to compare with, so this checks the origin instead: the
/// bundled-asset origins (`tauri://localhost` on macOS/Linux,
/// `http(s)://tauri.localhost` on Windows) and, in a debug build only, the
/// Vite dev server named in tauri.conf.json.
pub fn is_app_url(target: &Url, debug_build: bool) -> bool {
    let host = target.host_str().unwrap_or("");
    match target.scheme() {
        "tauri" => host == "localhost",
        "http" | "https" if host == "tauri.localhost" => true,
        "http" => debug_build && host == "localhost" && target.port() == Some(DEV_PORT),
        _ => false,
    }
}

/// Must match build.devUrl in tauri.conf.json.
pub const DEV_PORT: u16 = 5173;

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn external() {
        assert!(external_url_allowed("https://example.com/x"));
        assert!(!external_url_allowed("http://example.com"));
        assert!(!external_url_allowed("file:///etc/passwd"));
        assert!(!external_url_allowed("ms-msdt:/id"));
        assert!(!external_url_allowed("not a url"));
    }

    #[test]
    fn app_urls() {
        assert!(is_app_url(&u("tauri://localhost/index.html#a"), false));
        assert!(is_app_url(&u("http://tauri.localhost/index.html"), false));
        assert!(is_app_url(&u("https://tauri.localhost/"), false));
        assert!(!is_app_url(&u("http://localhost:5173/"), false));
        assert!(is_app_url(&u("http://localhost:5173/"), true));
        assert!(!is_app_url(&u("http://localhost:9999/"), true));
        assert!(!is_app_url(&u("https://evil.example/"), true));
        assert!(!is_app_url(&u("file:///C:/x.html"), true));
        assert!(!is_app_url(&u("tauri://evil/"), false));
    }
}
