// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The window is built with Core's planned address before Core has served
//! (core_host_start.rs). If Core then fails, or binds another port (the reserved one was
//! taken in between), a page holding the planned address must never load: the app
//! navigation is turned away and replaced by the same URL plus `?<core_error_param>=<message>`
//! or `?<core_url_param>=http://127.0.0.1:<port>`, which the init script reads (and drops from
//! the URL) to define `<core_global>` accordingly (names: [`AppId`]:
//! `core_error_param`, `core_url_param`, `core_global`). The token never travels in the URL: it is the shell's
//! and does not change. The global stays defined before any page script, frozen.

use std::sync::{Arc, OnceLock};

use url::Url;

use crate::core_start::CoreInfo;
use crate::AppId;

/// What the page must be told on top of the plan, once Core has served or failed.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Planned,
    Moved(String),
    Failed(String),
}

/// Core's outcome, shared by setup (sets it) and the window's navigation handler (reads it).
#[derive(Clone)]
pub struct CoreGate(&'static AppId, Arc<OnceLock<Outcome>>);

impl CoreGate {
    pub fn new(id: &'static AppId) -> Self {
        Self(id, Arc::default())
    }

    /// Settle once Core has served or failed.
    pub fn settle(&self, planned: &CoreInfo, actual: &CoreInfo) {
        let _ = self.1.set(outcome(planned, actual));
    }

    /// Where an app navigation to `target` goes instead, or None to let it through.
    pub fn redirect(&self, target: &Url) -> Option<Url> {
        redirect_for(self.0, self.1.get(), target)
    }
}

/// How Core's real start differs from the plan the page holds.
pub fn outcome(planned: &CoreInfo, actual: &CoreInfo) -> Outcome {
    let token_kept = planned.token.is_some() && planned.token == actual.token;
    match (&actual.error, &actual.url) {
        (Some(error), _) => Outcome::Failed(error.clone()),
        (None, Some(url)) if token_kept && planned.url.as_ref() == Some(url) => Outcome::Planned,
        (None, Some(url)) if token_kept => Outcome::Moved(url.clone()),
        _ => Outcome::Failed("Core did not start at the address the page was given".into()),
    }
}

/// Unsettled (setup has not returned: no page can load yet) and as-planned let it through;
/// otherwise every app page goes to the same URL carrying the correction, once.
pub(crate) fn redirect_for(id: &AppId, state: Option<&Outcome>, target: &Url) -> Option<Url> {
    let (key, value) = match state? {
        Outcome::Planned => return None,
        Outcome::Moved(url) => (id.core_url_param, url),
        Outcome::Failed(error) => (id.core_error_param, error),
    };
    if target.query_pairs().any(|(k, _)| k == id.core_error_param || k == id.core_url_param) {
        return None;
    }
    let mut to = target.clone();
    to.query_pairs_mut().append_pair(key, value);
    Some(to)
}

/// Runs before any page script, in the main window only.
pub fn init_script(id: &AppId, planned: &CoreInfo) -> String {
    // serde_json output is valid JS; `<` escaped so it can never close an inlined script element.
    let json =
        serde_json::to_string(planned).unwrap_or_else(|_| "null".into()).replace('<', "\\u003c");
    let name = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let (e, u, global) = (name(id.core_error_param), name(id.core_url_param), name(id.core_global));
    // A moved address is taken only as loopback http with a port: the page cannot be pointed elsewhere.
    format!(
        "(() => {{ const q = new URLSearchParams(location.search); const error = q.get({e}); const moved = q.get({u}); let info = {json}; \
if (error !== null) {{ info = {{ url: null, token: null, error }}; }} \
else if (moved !== null) {{ info = /^http:\\/\\/127\\.0\\.0\\.1:[0-9]{{1,5}}$/.test(moved) ? {{ ...info, url: moved }} : {{ url: null, token: null, error: 'Core address refused' }}; }} \
if (error !== null || moved !== null) {{ q.delete({e}); q.delete({u}); const s = q.toString(); \
history.replaceState(history.state, '', location.pathname + (s ? '?' + s : '') + location.hash); }} \
Object.defineProperty(window, {global}, {{ value: Object.freeze(info), writable: false, configurable: false }}); }})();"
    )
}

#[cfg(test)]
#[path = "core_gate_tests.rs"]
mod tests;
