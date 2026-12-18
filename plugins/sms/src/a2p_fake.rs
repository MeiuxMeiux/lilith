//! The A2P submission seam and its in-memory fake. No egress-backed provider exists:
//! a live one (when the keeper wires it) goes through lilith-egress on recorded
//! fixtures, and [`crate::A2p::execute`] holds the live cap before calling it.

use std::sync::Mutex;

use serde_json::Value;

use crate::a2p_plan::{A2pStep, DryRun};

/// Where approved dry runs are submitted. Sync: a host bridges async egress.
pub trait A2pProvider: Send + Sync {
    /// The account id the provider's credential belongs to.
    fn account(&self) -> String;
    /// True when a submission registers for real (paid). Default true: unknown = live.
    fn is_live(&self) -> bool {
        true
    }
    /// Submit one approved dry run exactly as planned; returns the resource id.
    fn submit(&self, run: &DryRun) -> Result<String, String>;
}

/// One recorded submission.
#[derive(Debug, Clone, PartialEq)]
pub struct FakeSubmit {
    pub step: A2pStep,
    pub endpoint: &'static str,
    pub body: Value,
}

/// In-memory provider: records every submission, never reaches egress.
#[derive(Debug)]
pub struct FakeA2p {
    account: String,
    live: bool,
    fail: bool,
    calls: Mutex<Vec<FakeSubmit>>,
}

impl FakeA2p {
    pub fn new(account: &str) -> Self {
        Self {
            account: account.into(),
            live: false,
            fail: false,
            calls: Mutex::default(),
        }
    }
    /// Tests: claim to be live (paid), to prove the cap and keeper guards.
    pub fn claiming_live(mut self) -> Self {
        self.live = true;
        self
    }
    /// Tests: every submission fails.
    pub fn failing(mut self) -> Self {
        self.fail = true;
        self
    }
    pub fn calls(&self) -> Vec<FakeSubmit> {
        self.calls.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}

impl A2pProvider for FakeA2p {
    fn account(&self) -> String {
        self.account.clone()
    }
    fn is_live(&self) -> bool {
        self.live
    }
    fn submit(&self, run: &DryRun) -> Result<String, String> {
        let mut calls = self.calls.lock().unwrap_or_else(|p| p.into_inner());
        calls.push(FakeSubmit {
            step: run.step,
            endpoint: run.endpoint,
            body: run.body.clone(),
        });
        if self.fail {
            return Err("fake failure".into());
        }
        Ok(format!("fake-{}-{:04}", run.step.as_str(), calls.len()))
    }
}
