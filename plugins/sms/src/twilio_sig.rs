//! MSG-03: Twilio's inbound signature. `X-Twilio-Signature` = base64 HMAC-SHA1, keyed by
//! the account's auth token, over the full URL followed by every POST param sorted by
//! name as name + value (the same message as [`crate::sig::message`]). The plugin never
//! holds the token: the host computes the tag in the vault ([`Tag1`]); `None` = refused.
//! A verified message then takes the same path as [`Sms::inbound`]: STOP/START are
//! committed to the insert-only opt-out log before any business hook runs.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

use crate::error::{Result, SmsError};
use crate::inbound::{Handled, Inbound, Webhook};
use crate::sig::{message, SigRefusal};
use crate::Sms;

/// The host's MAC op: HMAC-SHA1 of the message under the Twilio auth token.
pub type Tag1<'a> = &'a dyn Fn(&[u8]) -> Option<[u8; 20]>;

/// The header Twilio signs with.
pub const TWILIO_HEADER: &str = "x-twilio-signature";

/// Verify `sig` (base64) for `url` + `params`. Parsed before the vault is asked.
pub fn verify(
    tag: Tag1<'_>,
    url: &str,
    params: &[(String, String)],
    sig: Option<&str>,
) -> std::result::Result<(), SigRefusal> {
    let sig = sig.map(str::trim).filter(|s| !s.is_empty());
    let sig = sig.ok_or(SigRefusal::Unsigned)?;
    let raw = STANDARD.decode(sig).map_err(|_| SigRefusal::Malformed)?;
    if raw.len() != 20 {
        return Err(SigRefusal::Malformed);
    }
    let want = tag(&message(url, params)).ok_or(SigRefusal::NoSecret)?;
    let diff = want.iter().zip(&raw).fold(0u8, |d, (x, y)| d | (x ^ y));
    if std::hint::black_box(diff) == 0 {
        Ok(())
    } else {
        Err(SigRefusal::Mismatch)
    }
}

impl Sms {
    /// A Twilio inbound message (params `From`, `Body`): verify, then STOP/START, then `hook`.
    pub fn twilio_inbound<F>(&self, tag: Tag1<'_>, wh: &Webhook<'_>, hook: F) -> Result<Handled>
    where
        F: FnOnce(&Inbound) -> std::result::Result<(), String>,
    {
        verify(tag, wh.url, wh.params, wh.signature).map_err(SmsError::Signature)?;
        let get = |k: &str| {
            wh.params
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.as_str())
        };
        self.accept_verified(get("From").unwrap_or(""), get("Body").unwrap_or(""), hook)
    }
}
