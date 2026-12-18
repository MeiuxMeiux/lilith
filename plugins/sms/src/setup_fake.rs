//! The setup provider seam and its in-memory fake. Mutating calls take a [`Labelled`],
//! which only a label match inside this crate can make: an unlabelled resource (one we
//! did not create) can be listed but never changed or deleted. There is no delete.

use std::sync::Mutex;

use crate::provider::ProviderError;
use crate::setup_plan::Step;

/// A provider-side resource as listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub id: String,
    pub kind: Step,
    /// Our label `lilith:<instance>:<purpose>`, or anything else (then never touched).
    pub label: String,
}

/// A resource proven to carry exactly our label (private field, crate-only constructor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labelled<T>(T);

impl Labelled<Resource> {
    /// `Some` only when `r` carries exactly `label`.
    pub(crate) fn matching(r: Resource, label: &str) -> Option<Self> {
        (r.label == label).then_some(Self(r))
    }
    pub fn get(&self) -> &Resource {
        &self.0
    }
}

/// A registration provider. Sync: the host bridges async egress.
pub trait SetupProvider: Send + Sync {
    /// The account id the provider's credential belongs to.
    fn account(&self) -> String;
    /// True when calls register for real (paid). Default true: unknown means live.
    fn is_live(&self) -> bool {
        true
    }
    fn list(&self, kind: Step) -> Result<Vec<Resource>, ProviderError>;
    fn create(&self, kind: Step, label: &str) -> Result<Resource, ProviderError>;
    /// Bind `child` (a number, the webhooks) to `target` (the service).
    fn attach(
        &self,
        target: &Labelled<Resource>,
        child: &Labelled<Resource>,
    ) -> Result<(), ProviderError>;
}

/// One mutating call that reached the fake: (op, resource id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeCall {
    pub op: &'static str,
    pub id: String,
}

#[derive(Debug, Default)]
struct Inner {
    resources: Vec<Resource>,
    calls: Vec<FakeCall>,
}

/// In-memory provider for tests: never egress, records every mutating call.
#[derive(Debug)]
pub struct FakeSetup {
    account: String,
    live: bool,
    inner: Mutex<Inner>,
}

impl FakeSetup {
    pub fn new(account: &str) -> Self {
        Self {
            account: account.into(),
            live: false,
            inner: Mutex::new(Inner::default()),
        }
    }
    /// Pretend to be a live provider (the wizard must refuse it).
    pub fn as_live(mut self) -> Self {
        self.live = true;
        self
    }
    /// Seed a pre-existing resource (labelled or not).
    pub fn with(self, kind: Step, id: &str, label: &str) -> Self {
        self.lock().resources.push(Resource {
            id: id.into(),
            kind,
            label: label.into(),
        });
        self
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn calls(&self) -> Vec<FakeCall> {
        self.lock().calls.clone()
    }
    /// Mutating calls that named resource `id` (created or attached to/from).
    pub fn touched(&self, id: &str) -> usize {
        self.lock().calls.iter().filter(|c| c.id == id).count()
    }
    pub fn resources(&self) -> Vec<Resource> {
        self.lock().resources.clone()
    }
}

impl SetupProvider for FakeSetup {
    fn account(&self) -> String {
        self.account.clone()
    }
    fn is_live(&self) -> bool {
        self.live
    }
    fn list(&self, kind: Step) -> Result<Vec<Resource>, ProviderError> {
        let g = self.lock();
        Ok(g.resources
            .iter()
            .filter(|r| r.kind == kind)
            .cloned()
            .collect())
    }
    fn create(&self, kind: Step, label: &str) -> Result<Resource, ProviderError> {
        if !label.starts_with("lilith:") {
            return Err(ProviderError::Unlabelled(label.into()));
        }
        let mut g = self.lock();
        let id = format!("fake-{}-{}", kind.as_str(), g.resources.len() + 1);
        let r = Resource {
            id: id.clone(),
            kind,
            label: label.into(),
        };
        g.resources.push(r.clone());
        g.calls.push(FakeCall { op: "create", id });
        Ok(r)
    }
    fn attach(&self, t: &Labelled<Resource>, c: &Labelled<Resource>) -> Result<(), ProviderError> {
        let mut g = self.lock();
        for id in [&t.get().id, &c.get().id] {
            g.calls.push(FakeCall {
                op: "attach",
                id: id.clone(),
            });
        }
        Ok(())
    }
}
