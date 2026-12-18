//! The connect screen's state, the one calendar choice and disconnect.

use super::TESTING_LIFE_MS;
use crate::error::{CalError, Result};
use crate::store::Calendar;

/// The connect screen: not connected, test user, connected, error.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ConnectState {
    NotConnected,
    /// Connected through a client in testing: the grant lapses at `lapses_ms`.
    TestUser {
        calendar: String,
        lapses_ms: i64,
    },
    Connected {
        calendar: String,
    },
    Error {
        error: String,
    },
}

impl Calendar {
    /// Use calendar `id` (`primary` or an address); the one calendar read and written.
    pub fn google_choose(&self, id: &str) -> Result<()> {
        let ok = !id.is_empty() && id.len() <= 256 && !id.chars().any(char::is_whitespace);
        if !ok || id.chars().any(char::is_control) {
            return Err(CalError::Invalid("calendar id".into()));
        }
        self.g_set("calendar_id", id.to_string())
    }

    /// Stop using Google (the row keeps history; the token name is cleared).
    pub fn google_disconnect(&self) -> Result<()> {
        self.g_set("refresh_name", String::new())?;
        self.g_error("")
    }

    pub fn google_state(&self) -> Result<ConnectState> {
        let c = self.g_conf()?;
        let calendar = if c.calendar_id.is_empty() {
            "primary".into()
        } else {
            c.calendar_id
        };
        Ok(
            match (
                c.refresh_name.is_empty(),
                c.last_error.is_empty(),
                c.testing,
            ) {
                (_, false, _) => ConnectState::Error {
                    error: c.last_error,
                },
                (true, _, _) => ConnectState::NotConnected,
                (false, _, true) => {
                    let lapses_ms = c.connected_ms + TESTING_LIFE_MS;
                    ConnectState::TestUser {
                        calendar,
                        lapses_ms,
                    }
                }
                (false, _, false) => ConnectState::Connected { calendar },
            },
        )
    }
}
