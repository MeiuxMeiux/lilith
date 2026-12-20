// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! An app's media schemes ([`crate::App::MEDIA_SCHEMES`], e.g.
//! `<app>-track`): each request goes to the in-process Core's
//! `/v1/media/*` route ([`crate::App::media_path`]) with the per-launch bearer,
//! which `<audio>` cannot send itself; Core resolves the ids, answers HEAD and
//! byte ranges (206 / 416, a 206 cut to one slice) and sets the content type.
//! The shell copies the answer back. Anything Core refuses, or a Core that is
//! not running, is an empty 404, as Electron answered every failure.

use tauri::http::Uri;
use tauri::Manager;

use crate::core_start::CoreInfo;
use crate::App;

/// The id and the remaining path segments of one scheme URL, or `None`.
/// `<scheme>://<id>` (WebKitGTK, WKWebView) carries the id as the host. On
/// WebView2 the page loads `http://<scheme>.localhost/<id>`, but wry
/// (custom_protocol_workaround::revert_uri_work_around) hands the handler
/// `<scheme>://localhost/<id>`: the id is the first path segment. The
/// unrewritten `http://<scheme>.localhost/<id>` is accepted too. Ids are
/// lowercased, as Chromium's standard-scheme hostname was in Electron. Core
/// validates every id (never `localhost`); this only reads the shape.
pub fn split<'a>(scheme: &str, uri: &'a Uri) -> Option<(String, Vec<&'a str>)> {
    let host = uri.host()?.to_ascii_lowercase();
    let mut segments: Vec<&str> = uri.path().split('/').filter(|s| !s.is_empty()).collect();
    let webview2_host = format!("{scheme}.localhost");
    let authority = if host == "localhost" || host == webview2_host {
        if segments.is_empty() {
            return None;
        }
        segments.remove(0).to_ascii_lowercase()
    } else {
        host
    };
    Some((authority, segments))
}

/// Every [`crate::App::MEDIA_SCHEMES`] answered through Core.
pub fn register<A: App>(mut builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    for &scheme in A::MEDIA_SCHEMES {
        builder = builder.register_asynchronous_uri_scheme_protocol(
            scheme,
            move |ctx, request, responder| {
                let info = ctx.app_handle().try_state::<CoreInfo>().map(|s| s.inner().clone());
                let path = A::media_path(scheme, request.uri());
                tauri::async_runtime::spawn(async move {
                    responder.respond(answer(scheme, path, info, request).await)
                });
            },
        );
    }
    builder
}

/// WebKitGTK refuses a cross-scheme `fetch` to a scheme its security manager
/// does not list as CORS-enabled, before the handler runs. Linux only; WebView2
/// serves the schemes as http://<scheme>.localhost and needs no call.
#[cfg(target_os = "linux")]
pub fn allow_cross_origin(window: &tauri::WebviewWindow, schemes: &'static [&'static str]) {
    let _ = window.with_webview(move |webview| {
        use webkit2gtk::{SecurityManagerExt, WebContextExt, WebViewExt};
        let manager = webview.inner().context().and_then(|c| c.security_manager());
        if let Some(manager) = manager {
            for scheme in schemes {
                manager.register_uri_scheme_as_cors_enabled(scheme);
            }
        }
    });
}

#[path = "media_answer.rs"]
mod answer;
pub use self::answer::answer;

#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
