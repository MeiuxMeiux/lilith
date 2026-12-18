//! In-memory provider for tests: records every call that reaches it, never egress.
//! It enforces the provider contract (account match, labelled resources only).

use std::sync::Mutex;

use crate::provider::{Call, ProviderError, SmsProvider};

/// One call that reached the fake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub account: String,
    pub label: String,
    pub to: String,
    pub body: String,
}

#[derive(Debug)]
pub struct FakeProvider {
    account: String,
    labels: Vec<String>,
    fail: Option<String>,
    calls: Mutex<Vec<Recorded>>,
}

impl FakeProvider {
    /// A fake on `account` owning sender resources with these labels.
    pub fn new(account: &str, labels: &[&str]) -> Self {
        Self {
            account: account.into(),
            labels: labels.iter().map(|l| l.to_string()).collect(),
            fail: None,
            calls: Mutex::new(Vec::new()),
        }
    }
    /// Every accepted call fails with `why` (after being recorded).
    pub fn failing(mut self, why: &str) -> Self {
        self.fail = Some(why.into());
        self
    }
    pub fn calls(&self) -> Vec<Recorded> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }
    pub fn count(&self) -> usize {
        self.calls().len()
    }
}

impl SmsProvider for FakeProvider {
    fn account(&self) -> String {
        self.account.clone()
    }
    fn send(&self, c: &Call<'_>) -> Result<String, ProviderError> {
        let n = {
            let mut calls = self
                .calls
                .lock()
                .map_err(|_| ProviderError::Failed("poisoned".into()))?;
            calls.push(Recorded {
                account: c.account.into(),
                label: c.label.into(),
                to: c.to.into(),
                body: c.body.into(),
            });
            calls.len()
        };
        if c.account != self.account {
            return Err(ProviderError::AccountMismatch);
        }
        if !self.labels.iter().any(|l| l == c.label) {
            return Err(ProviderError::Unlabelled(c.label.into()));
        }
        match &self.fail {
            Some(why) => Err(ProviderError::Failed(why.clone())),
            None => Ok(format!("fake-{n}")),
        }
    }
}
