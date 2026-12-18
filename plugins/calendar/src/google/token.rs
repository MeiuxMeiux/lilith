//! The access token: refreshed through the vault-held refresh token when it is within a
//! minute of expiry (or on a 401), stored back in the vault. A revoked grant
//! (`invalid_grant`) is the Error state: the owner connects again.

use super::connect::TokenAnswer;
use super::{Call, Keep, Val, Wire, ACCESS_NAME, CLIENT_SECRET_NAME, REFRESH_NAME, TOKEN_URL};
use crate::error::{CalError, Result};
use crate::store::Calendar;

/// Refresh this long before the access token runs out.
const SKEW_MS: i64 = 60_000;

impl Calendar {
    fn g_refresh(&self, wire: &dyn Wire, keep: &dyn Keep) -> Result<()> {
        let conf = self.g_conf()?;
        if conf.refresh_name.is_empty() {
            return Err(CalError::Fetch("google is not connected".into()));
        }
        let form = vec![
            ("grant_type", Val::Plain("refresh_token".into())),
            ("refresh_token", Val::Secret(REFRESH_NAME)),
            ("client_id", Val::Plain(conf.client_id)),
            ("client_secret", Val::Secret(CLIENT_SECRET_NAME)),
        ];
        let url = TOKEN_URL.to_string();
        let call = Call {
            method: "POST",
            url,
            bearer: None,
            form,
            json: None,
        };
        let fail = |e: &str| self.g_error(e).and(Err(CalError::Fetch(e.to_string())));
        let ans: TokenAnswer = match wire.send(&call) {
            Ok((200, body)) => match serde_json::from_slice(&body) {
                Ok(a) => a,
                Err(_) => return fail("token answer unreadable"),
            },
            Ok((400 | 401, body)) if String::from_utf8_lossy(&body).contains("invalid_grant") => {
                return fail("Google access was removed or lapsed; connect again")
            }
            Ok((s, _)) => return Err(CalError::Fetch(format!("token refresh answered {s}"))),
            Err(f) => return Err(CalError::Fetch(format!("token refresh: {f}"))),
        };
        keep.put(ACCESS_NAME, &ans.access_token)
            .map_err(CalError::Seal)?;
        self.g_set("access_until_ms", self.now() + ans.expires_in * 1000)
    }

    /// Send an API call with a fresh access token; one refresh and retry on a 401.
    pub(crate) fn g_send(
        &self,
        wire: &dyn Wire,
        keep: &dyn Keep,
        call: &Call,
    ) -> Result<(u16, Vec<u8>)> {
        if self.g_conf()?.access_until_ms - SKEW_MS <= self.now() {
            self.g_refresh(wire, keep)?;
        }
        let send = || wire.send(call).map_err(|f| CalError::Fetch(f.to_string()));
        let first = send()?;
        if first.0 != 401 {
            return Ok(first);
        }
        self.g_refresh(wire, keep)?;
        send()
    }
}
