//! The provider seam. Implementations (the egress-backed one is W5-11b) must refuse a
//! call whose `account` is not their credential's account, and act only on a sender
//! resource labelled exactly `call.label`. [`Pinned`] checks the account first, so a
//! mismatched provider is never asked to send.

use crate::error::{Result, SmsError};

/// One outbound message as the provider sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Call<'a> {
    /// The pinned account id; the provider refuses on mismatch.
    pub account: &'a str,
    /// `lilith:<instance>:<purpose>`: the only resource the provider may act on.
    pub label: &'a str,
    pub to: &'a str,
    pub body: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("account mismatch")]
    AccountMismatch,
    #[error("no resource labelled {0}")]
    Unlabelled(String),
    #[error("{0}")]
    Failed(String),
}

/// A message provider. Sync: the host bridges async egress.
pub trait SmsProvider: Send + Sync {
    /// The account id the provider's credential belongs to.
    fn account(&self) -> String;
    /// Send one message; returns the provider's message id.
    fn send(&self, call: &Call<'_>) -> std::result::Result<String, ProviderError>;
}

/// A provider bound to the pinned account and instance. Built only inside a `Live`.
pub struct Pinned<'a> {
    pub(crate) p: &'a dyn SmsProvider,
    pub(crate) account: &'a str,
    pub(crate) instance: &'a str,
}

impl std::fmt::Debug for Pinned<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pinned")
            .field("instance", &self.instance)
            .finish_non_exhaustive()
    }
}

impl Pinned<'_> {
    /// Send under `lilith:<instance>:<purpose>`, refusing a provider on another account.
    pub fn send(&self, purpose: &str, to: &str, body: &str) -> Result<String> {
        if self.account.is_empty() || self.p.account() != self.account {
            return Err(SmsError::AccountMismatch);
        }
        let label = label(self.instance, purpose)?;
        let call = Call {
            account: self.account,
            label: &label,
            to,
            body,
        };
        self.p.send(&call).map_err(|e| match e {
            ProviderError::AccountMismatch => SmsError::AccountMismatch,
            other => SmsError::Provider(other.to_string()),
        })
    }
}

/// `lilith:<instance>:<purpose>`; both parts `[a-z0-9_-]{1,40}`.
pub fn label(instance: &str, purpose: &str) -> Result<String> {
    for part in [instance, purpose] {
        let ok = (1..=40).contains(&part.len())
            && part
                .bytes()
                .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'));
        if !ok {
            return Err(SmsError::Invalid(format!("label part {part:?}")));
        }
    }
    Ok(format!("lilith:{instance}:{purpose}"))
}
