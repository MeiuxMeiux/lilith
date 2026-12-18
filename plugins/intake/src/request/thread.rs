//! MSG-03 reply threads: a text from a handset joins the booking it belongs to. The
//! sender's E.164 number is matched against the phone each live request typed (new, held
//! or accepted; the newest wins), so "(555) 010-2000" on the form meets "+15550102000"
//! from the carrier. No match = nothing kept here. Carrier keywords (STOP/START/HELP)
//! never reach this: the SMS plugin handles them first and the host skips them.

use serde::{Deserialize, Serialize};

use super::model::Request;
use super::read::{parse, ROW};
use crate::error::Result;
use crate::intake::Intake;

/// Longest body kept (Twilio's concatenated limit); longer texts are cut, never refused.
pub const MAX_THREAD_BODY: usize = 1600;
/// Live requests scanned for a phone match.
const SCAN: i64 = 500;

/// One message in a request's thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadMsg {
    pub seq: i64,
    pub request_id: String,
    /// "in" (from the guest) or "out".
    pub dir: String,
    pub channel: String,
    pub body: String,
    pub at_ms: i64,
}

/// Digits a number is compared by: `+` and country code kept, punctuation dropped; a bare
/// 10-digit number reads as North American (`1` prefixed). `None` under 8 digits.
pub fn phone_key(s: &str) -> Option<String> {
    let d: String = s.chars().filter(char::is_ascii_digit).collect();
    let d = match (s.trim_start().starts_with('+'), d.len()) {
        (false, 10) => format!("1{d}"),
        _ => d,
    };
    (8..=15).contains(&d.len()).then_some(d)
}

const MSG: &str = "SELECT json_object('seq', seq, 'request_id', request_id, 'dir', dir,
  'channel', channel, 'body', body, 'at_ms', at_ms) FROM intake_thread";

impl Intake {
    /// The newest live request whose typed phone matches `from`, if any.
    pub fn request_by_phone(&self, from: &str) -> Result<Option<Request>> {
        let Some(key) = phone_key(from) else {
            return Ok(None);
        };
        let sql = format!(
            "{ROW} WHERE status IN ('new', 'held', 'accepted')
             AND json_extract(details, '$.phone') IS NOT NULL
             ORDER BY created_ms DESC, id DESC LIMIT {SCAN}"
        );
        let rows = parse::<Request>(self.store.read(|t| t.all::<(String,)>(&sql, ()))?)?;
        Ok(rows.into_iter().find(|r| {
            let typed = r.details.get("phone").and_then(|v| v.as_str());
            typed.and_then(phone_key).is_some_and(|k| k == key)
        }))
    }

    /// File an inbound text from `from` into its request's thread: the request id, or
    /// `None` when no live request typed that number (nothing stored).
    pub fn thread_inbound(&self, from: &str, body: &str) -> Result<Option<String>> {
        let Some(r) = self.request_by_phone(from)? else {
            return Ok(None);
        };
        let body: String = body.chars().take(MAX_THREAD_BODY).collect();
        let now = self.now();
        self.store.write(|t| {
            t.execute(
                "INSERT INTO intake_thread (request_id, dir, channel, body, at_ms)
                 VALUES (?1, 'in', 'sms', ?2, ?3)",
                (&r.id, &body, now),
            )
        })?;
        Ok(Some(r.id))
    }

    /// A request's thread, oldest first.
    pub fn thread(&self, id: &str) -> Result<Vec<ThreadMsg>> {
        let sql = format!("{MSG} WHERE request_id = ?1 ORDER BY seq");
        parse(self.store.read(|t| t.all::<(String,)>(&sql, [id]))?)
    }
}
