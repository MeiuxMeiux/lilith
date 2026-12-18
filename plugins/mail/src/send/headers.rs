//! Custom message headers (M8-04c). Names are allowlisted and CR/LF (any control char)
//! is refused, both at enqueue and again at send. `List-Unsubscribe` carries a signed
//! token, so it is never stored: the outbox keeps an [`Unsub`] reference and the URL is
//! rebuilt from the Sealer at send time, together with `List-Unsubscribe-Post`.

use lilith_sdk::caps::CapError;

use crate::lists::{Lists, Sealer};

/// Headers a caller may store on a message: list id, threading on replies, Reply-To
/// (sent as Postmark's `ReplyTo`) and the forward loop marker.
pub const STORED: &[&str] = &[
    "List-Id",
    "In-Reply-To",
    "References",
    "Reply-To",
    FORWARD_MARK,
];
/// Every header name that may reach the wire as a Postmark `Headers` entry.
pub const WIRE: &[&str] = &[
    "List-Id",
    "List-Unsubscribe",
    "List-Unsubscribe-Post",
    "In-Reply-To",
    "References",
    "Reply-To",
    FORWARD_MARK,
];
/// Loop guard on forwards: an inbound message carrying it is never forwarded again.
pub const FORWARD_MARK: &str = "X-Lilith-Forward";
/// Largest accepted header value (bytes).
const MAX_VALUE: usize = 2000;

/// Reference to one subscription's one-click unsubscribe (no token stored).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsub {
    /// Absolute plugin mount URL from config, e.g. `https://nocturne.example/p/mail`.
    pub base: String,
    pub sub_id: i64,
    pub list_id: i64,
}

fn refused(why: String) -> CapError {
    CapError::Backend(format!("mail header refused: {why}"))
}

fn clean(v: &str) -> bool {
    v.len() <= MAX_VALUE && !v.chars().any(char::is_control)
}

/// One header against `allowed`: name listed (exact case), name and value free of CR/LF.
pub fn check(allowed: &[&str], name: &str, value: &str) -> Result<(), CapError> {
    if !allowed.contains(&name) {
        return Err(refused(format!("{name:?} is not allowlisted")));
    }
    if !clean(name) || !clean(value) {
        return Err(refused(format!("{name}: control character or too long")));
    }
    Ok(())
}

/// Validate what a caller asks to store; JSON for `headers_json` (`None` when empty).
pub fn encode(hs: &[(String, String)], unsub: Option<&Unsub>) -> Result<Option<String>, CapError> {
    for (n, v) in hs {
        check(STORED, n, v)?;
    }
    if let Some(u) = unsub {
        let ok = clean(&u.base) && u.base.starts_with("https://") && !u.base.contains('>');
        if !ok {
            return Err(refused("unsubscribe base must be a clean https URL".into()));
        }
    }
    Ok((!hs.is_empty()).then(|| serde_json::json!(hs).to_string()))
}

/// Parse `headers_json` (absent or malformed = no headers; checked again at send).
pub fn decode(json: Option<&str>) -> Vec<(String, String)> {
    json.and_then(|j| serde_json::from_str(j).ok())
        .unwrap_or_default()
}

/// The headers that go on the wire: stored ones plus the rebuilt RFC 8058 pair.
pub fn wire(
    s: &dyn Sealer,
    stored: &[(String, String)],
    unsub: Option<&Unsub>,
) -> Result<Vec<(String, String)>, CapError> {
    let mut out = stored.to_vec();
    if let Some(u) = unsub {
        let pair = Lists::new(s).list_headers(&u.base, u.sub_id, u.list_id);
        out.extend(pair.into_iter().map(|(n, v)| (n.to_string(), v)));
    }
    for (n, v) in &out {
        check(WIRE, n, v)?;
    }
    Ok(out)
}
