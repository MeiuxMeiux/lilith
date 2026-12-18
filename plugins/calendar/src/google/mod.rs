//! The `google` provider (DS-16): OAuth with state + PKCE, freebusy read on one chosen
//! calendar, an event written on accept and deleted on cancel, reconcile on drift.
//! - Scopes are exactly [`SCOPES`] (freebusy + events), never full calendar access.
//! - Secrets ride by vault name only: the client secret and refresh token appear in a
//!   request as [`Val::Secret`] and the access token as a bearer ref, so the host
//!   (lilith-egress under [`CAP_GOOGLE`]) swaps them in at the wire. The database holds
//!   the refresh token's vault NAME ([`REFRESH_NAME`]), never a token.
//! - Tests replay recorded fixtures through a [`Wire`]; nothing goes out.

mod api;
mod connect;
mod pkce;
mod provider;
mod reconcile;
mod state;
mod store;
mod token;

pub use connect::Started;
pub use pkce::{b64url, challenge, event_id};
pub use provider::Google;
pub use reconcile::Reconciled;
pub use state::ConnectState;

use crate::source::FetchFail;

/// The egress capability every google call is made under.
pub const CAP_GOOGLE: &str = "calendar:google";
/// Hosts host egress registers for [`CAP_GOOGLE`].
pub const GOOGLE_HOSTS: &[&str] = &["oauth2.googleapis.com", "www.googleapis.com"];
/// Where the owner is sent to consent (a browser redirect, not an egress call).
pub const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const API: &str = "https://www.googleapis.com/calendar/v3";
/// Read busy time and write our own events; nothing else.
pub const SCOPES: &str = "https://www.googleapis.com/auth/calendar.freebusy \
https://www.googleapis.com/auth/calendar.events";
/// Vault names (manifest `secrets`): the OAuth client secret, the refresh token and the
/// short-lived access token.
pub const CLIENT_SECRET_NAME: &str = "google_calendar_client_secret";
pub const REFRESH_NAME: &str = "google_calendar_refresh_token";
pub const ACCESS_NAME: &str = "google_calendar_access_token";
/// Provider id; also the `calendar_sync` source row for the banner.
pub const GOOGLE: &str = "google";
/// An OAuth start is good for this long.
pub const PENDING_MS: i64 = 10 * 60_000;
/// Refresh tokens of a client in testing lapse after 7 days.
pub const TESTING_LIFE_MS: i64 = 7 * 86_400_000;

/// A form value: plain text, or a vault name the host swaps in at the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Val {
    Plain(String),
    Secret(&'static str),
}

/// One outbound call as the plugin describes it. No secret value is ever in here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub method: &'static str,
    pub url: String,
    /// Vault name of a bearer token (`Authorization: Bearer <vault value>`).
    pub bearer: Option<&'static str>,
    /// `application/x-www-form-urlencoded` body.
    pub form: Vec<(&'static str, Val)>,
    /// `application/json` body.
    pub json: Option<String>,
}

impl Call {
    pub(crate) fn api(method: &'static str, url: String, json: Option<String>) -> Self {
        let bearer = Some(ACCESS_NAME);
        let form = Vec::new();
        Self {
            method,
            url,
            bearer,
            form,
            json,
        }
    }
}

/// Sends a [`Call`] through lilith-egress under [`CAP_GOOGLE`]: (status, body).
pub trait Wire: Send + Sync {
    fn send(&self, call: &Call) -> std::result::Result<(u16, Vec<u8>), FetchFail>;
}

/// Write-only vault port: store a value under a granted name. Never reads back.
pub trait Keep: Send + Sync {
    fn put(&self, name: &str, value: &str) -> std::result::Result<(), String>;
}
