//! MSG-01: [`TwilioProvider`], the egress-backed [`SmsProvider`]. Sync like every provider:
//! each send runs the egress future to completion on a scoped thread with the host's
//! runtime handle, so it never blocks inside an async task's own context. It acts only on
//! labels it was given a sender for (else `Unlabelled`) and refuses another account.

use lilith_sdk::caps::EgressPort;
use std::sync::Arc;
use tokio::runtime::Handle;

use crate::provider::{Call, ProviderError, SmsProvider};
use crate::twilio::{account_sid, e164, outcome, request, Sender};

/// Twilio on one account; `secret` is the vault entry holding the `Authorization` value.
pub struct TwilioProvider {
    account: String,
    secret: String,
    senders: Vec<(String, Sender)>,
    egress: Arc<dyn EgressPort>,
    rt: Handle,
}

impl std::fmt::Debug for TwilioProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TwilioProvider")
            .field("account", &self.account)
            .field("senders", &self.senders)
            .finish_non_exhaustive()
    }
}

impl TwilioProvider {
    /// `None` unless `account` is an `AC…` sid and `secret` a non-empty vault name.
    pub fn new(
        account: &str,
        secret: &str,
        egress: Arc<dyn EgressPort>,
        rt: Handle,
    ) -> Option<Self> {
        let ok =
            account_sid(account) && !secret.is_empty() && !secret.contains(char::is_whitespace);
        ok.then(|| Self {
            account: account.into(),
            secret: secret.into(),
            senders: Vec::new(),
            egress,
            rt,
        })
    }

    /// Send `label`'s messages from `sender` (`MG…` or E.164); `None` when it is neither.
    pub fn sender(mut self, label: &str, sender: &str) -> Option<Self> {
        let s = Sender::parse(sender)?;
        self.senders.retain(|(l, _)| l != label);
        self.senders.push((label.into(), s));
        Some(self)
    }
}

impl SmsProvider for TwilioProvider {
    fn account(&self) -> String {
        self.account.clone()
    }

    fn send(&self, call: &Call<'_>) -> Result<String, ProviderError> {
        if call.account != self.account {
            return Err(ProviderError::AccountMismatch);
        }
        let Some((_, from)) = self.senders.iter().find(|(l, _)| l == call.label) else {
            return Err(ProviderError::Unlabelled(call.label.into()));
        };
        if !e164(call.to) {
            return Err(ProviderError::Failed("to: not an E.164 number".into()));
        }
        let req = request(&self.account, &self.secret, from, call.to, call.body);
        let fut = self.egress.send(req);
        let res = std::thread::scope(|s| s.spawn(move || self.rt.block_on(fut)).join());
        let res = res.map_err(|_| ProviderError::Failed("egress thread panicked".into()))?;
        let res = res.map_err(|e| ProviderError::Failed(format!("egress: {e}")))?;
        outcome(&self.account, &res)
    }
}
