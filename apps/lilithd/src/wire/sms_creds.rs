//! MSG-02a: settings `credentials` = `off` (default) | `house` (MSG-05, keeper ask) | `byo`.
//! Only `byo` with an `AC…` account, an `MG…`/E.164 `sender` and [`BASIC`] set in the vault
//! builds Twilio, over the plugin's scoped egress (value swapped host-side, never read here;
//! manifest grants still decide). The $0 ledger cap refuses every paid send first anyway.
use std::sync::Arc;

use lilith_kernel::plugins::ports::SecretEgress;
use lilith_plugin_sms::{Call, ProviderError, SmsPlugin, SmsProvider, TwilioProvider};
use lilith_sdk::caps::{EgressPort, HttpFuture, HttpRequest};
use lilith_sdk::{Manifest, Plugin};
use serde_json::Value;

use super::Wiring;

/// Vault entry with the Twilio `Authorization` header value (`Basic base64(sid:token)`).
pub const BASIC: &str = "sms/twilio_basic";

/// The provider when texting is off, house or incomplete: no account, every call refused.
#[derive(Debug, Clone, Copy)]
pub struct Unwired;

impl SmsProvider for Unwired {
    fn account(&self) -> String {
        String::new()
    }
    fn send(&self, _: &Call<'_>) -> Result<String, ProviderError> {
        Err(ProviderError::Failed("no sms provider wired".into()))
    }
}

/// Whose provider keys the product uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    House,
    Byo,
}

/// The resolved credential state: what is set, and what is still missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub mode: Mode,
    pub account: String,
    pub sender: String,
    /// Plain-word gaps, empty when `byo` is ready.
    pub missing: Vec<&'static str>,
}

impl Plan {
    /// True only for `byo` with nothing missing.
    pub fn ready(&self) -> bool {
        self.mode == Mode::Byo && self.missing.is_empty()
    }
}

/// Read the live settings JSON (`None` = defaults: off). `secret_set` = the vault holds
/// [`BASIC`] (metadata only). An unknown mode reads as `off`.
pub fn plan(settings: Option<&str>, secret_set: bool) -> Plan {
    let v: Value = settings
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or(Value::Null);
    let text = |k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let mode = match text("credentials").as_str() {
        "byo" => Mode::Byo,
        "house" => Mode::House,
        _ => Mode::Off,
    };
    let (account, sender) = (text("account"), text("sender"));
    let mut missing = Vec::new();
    match mode {
        Mode::Off => missing.push("texting is off"),
        Mode::House => missing.push("house keys are not loaded on this box (keeper)"),
        Mode::Byo => {
            if !lilith_plugin_sms::twilio::account_sid(&account) {
                missing.push("account: an AC... account id");
            }
            if lilith_plugin_sms::twilio::Sender::parse(&sender).is_none() {
                missing.push("sender: an MG... service or a +E.164 number");
            }
            if !secret_set {
                missing.push("key: sms/twilio_basic in the vault");
            }
        }
    }
    Plan {
        mode,
        account,
        sender,
        missing,
    }
}

/// The byo provider: any label of this product sends from the one configured sender.
struct OneSender {
    plan: Plan,
    egress: Arc<dyn EgressPort>,
}

impl SmsProvider for OneSender {
    fn account(&self) -> String {
        self.plan.account.clone()
    }
    fn send(&self, call: &Call<'_>) -> Result<String, ProviderError> {
        let rt = tokio::runtime::Handle::try_current()
            .map_err(|_| ProviderError::Failed("no runtime".into()))?;
        let p = TwilioProvider::new(&self.plan.account, BASIC, self.egress.clone(), rt)
            .and_then(|p| p.sender(call.label, &self.plan.sender))
            .ok_or_else(|| ProviderError::Failed("byo credentials incomplete".into()))?;
        p.send(call)
    }
}

/// The provider for `plan`, or `None` (the caller keeps its unwired provider).
pub fn provider(plan: Plan, egress: Arc<dyn EgressPort>) -> Option<Arc<dyn SmsProvider>> {
    plan.ready()
        .then(|| Arc::new(OneSender { plan, egress }) as Arc<dyn SmsProvider>)
}

/// The plugin's egress, scoped to the sms manifest on each call (the host attaches late).
struct LateEgress(Wiring, Manifest);

impl EgressPort for LateEgress {
    fn send(&self, req: HttpRequest) -> HttpFuture<'_> {
        Box::pin(async move {
            let (_, h) = self.0.get()?;
            let scoped = SecretEgress::new(&h.egress, Some(&h.secrets.0), &h.audit, &self.1);
            scoped.send(req).await
        })
    }
}

/// The live pick from the settings and the vault's metadata for [`BASIC`] (never its value).
pub fn live(settings: Option<&str>, wiring: &Wiring) -> Option<Arc<dyn SmsProvider>> {
    let got = wiring.get().ok();
    let meta = got.and_then(|(_, h)| h.secrets.0.meta(BASIC).ok().flatten());
    let set = meta.is_some_and(|m| !m.fingerprint.is_empty());
    let (m, _) = Manifest::parse(SmsPlugin.manifest()).expect("sms manifest (compiled in)");
    provider(plan(settings, set), Arc::new(LateEgress(wiring.clone(), m)))
}
