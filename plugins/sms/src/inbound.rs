//! Inbound messages. Order: signature (refused before anything is read), then the
//! carrier keyword is committed, then the business hook runs behind `catch_unwind`.
//! A hook that errors or panics can never undo a STOP.

use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::error::{sql_int, Result, SmsError};
use crate::keyword::{self, Keyword};
use crate::optout::{self, Source};
use crate::{sig, Sms};

/// A webhook as received: full URL, form params, signature header value.
#[derive(Debug, Clone, Copy)]
pub struct Webhook<'a> {
    pub url: &'a str,
    pub params: &'a [(String, String)],
    pub signature: Option<&'a str>,
}

/// A verified inbound message, handed to the business hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inbound {
    pub from: String,
    pub body: String,
    /// Set when the body was a carrier keyword (already handled).
    pub keyword: Option<Keyword>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookOutcome {
    Ok,
    Err(String),
    Panicked,
}

/// What happened: the keyword handled (if any) and how the hook went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handled {
    pub inbound: Inbound,
    pub hook: HookOutcome,
}

fn param<'a>(params: &'a [(String, String)], name: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

impl Sms {
    /// Verify, apply STOP/START, then run `hook`. Params `from` (E.164) and `body`.
    pub fn inbound<F>(&self, tag: sig::Tag<'_>, wh: &Webhook<'_>, hook: F) -> Result<Handled>
    where
        F: FnOnce(&Inbound) -> std::result::Result<(), String>,
    {
        sig::verify(tag, wh.url, wh.params, wh.signature).map_err(SmsError::Signature)?;
        let get = |k| param(wh.params, k).unwrap_or("");
        self.accept_verified(get("from"), get("body"), hook)
    }

    /// The rest of [`Sms::inbound`], for a message whose provider signature was already
    /// verified by its own scheme ([`crate::twilio_sig`]). Never call it unverified.
    pub(crate) fn accept_verified<F>(&self, from: &str, body: &str, hook: F) -> Result<Handled>
    where
        F: FnOnce(&Inbound) -> std::result::Result<(), String>,
    {
        let from = optout::e164(from)?.to_string();
        let body = body.to_string();
        let kw = keyword::classify(&body);
        let now = sql_int(self.now())?;
        if let Some(k @ (Keyword::Stop | Keyword::Start)) = kw {
            let word = keyword::word(&body);
            let (s, out) = (self.sealer.as_ref(), k == Keyword::Stop);
            crate::seal::write(&self.store, |t| {
                optout::record(t, s, &from, (out, Source::Keyword, &word), now)
            })?;
        }
        let inbound = Inbound {
            from,
            body,
            keyword: kw,
        };
        let hook = match catch_unwind(AssertUnwindSafe(|| hook(&inbound))) {
            Ok(Ok(())) => HookOutcome::Ok,
            Ok(Err(e)) => HookOutcome::Err(e),
            Err(_) => HookOutcome::Panicked,
        };
        Ok(Handled { inbound, hook })
    }
}
