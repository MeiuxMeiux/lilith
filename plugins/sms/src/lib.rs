//! SMS (W5-11a library, W5-11b routes). Provider-neutral: a provider is anything
//! implementing [`SmsProvider`]; [`TwilioProvider`] (MSG-01) is the egress-backed one.
//!
//! - [`State`]: `not_set_up | untested | ok | degraded | down | off | capped`, default
//!   `off`, stored as insert-only revisions (the newest row decides).
//! - The provider handle is reachable only through a [`Live`] token from [`Sms::mode`],
//!   which is never issued in `off`, `capped`, `down` or `not_set_up`. Outbound sends
//!   additionally require `ok`.
//! - [`Pinned`]: every provider call carries the pinned account id (refused on mismatch)
//!   and the resource label `lilith:<instance>:<purpose>`.
//! - Inbound ([`Sms::inbound`]): HMAC-SHA256 over URL + sorted params, constant-time
//!   ([`sig`]); STOP/START/HELP ([`keyword`]) are committed before any business hook,
//!   which runs behind `catch_unwind`.
//! - Opt-outs ([`optout`]): insert-only revisions keyed by the number's keyed index;
//!   triggers refuse UPDATE and DELETE.
//! - Numbers at rest ([`seal`], W5-11c): only [`Sealer`] ciphertext + a keyed index;
//!   legacy plaintext rows are copied forward before use; a wrong key is refused.
//! - Outbound only via the outbox ([`Sms::send`]): refused when the state is not `ok`,
//!   the number opted out, in quiet hours, over the day cap, or when the ledger refuses
//!   the reserve (a $0 cap refuses every send). Money is integer micro-dollars.
//! - [`FakeProvider`] records calls in memory and never reaches egress.
//! - Routes ([`SmsWeb`], `web*`): signed webhooks `/hook/inbound|status` and the admin
//!   routes behind `sms.manage` (state off|untested only, masked opt-outs, step-up
//!   send-test). The price per message is prices.toml `sms.segment`.
//! - Setup wizard ([`Setup`], W5-12a): approval-gated, resumable, fake-only plan.
//! - A2P 10DLC wizard ([`A2p`], W5-09): rule-checked dry runs, audited, $0 live cap.
//!
//! No `Live` can be made outside this crate, and `Sms` hands out no provider:
//! ```compile_fail
//! fn reach(s: &lilith_plugin_sms::Sms) {
//!     let _ = &s.provider; // private: the handle exists only inside a Live token
//! }
//! ```
//! ```compile_fail
//! fn forge(p: lilith_plugin_sms::Pinned<'_>) -> lilith_plugin_sms::Live<'_> {
//!     lilith_plugin_sms::Live { pinned: p, state: lilith_plugin_sms::State::Ok }
//! }
//! ```

mod a2p;
mod a2p_error;
mod a2p_fake;
pub mod a2p_form;
mod a2p_hash;
mod a2p_plan;
pub mod a2p_rules;
mod a2p_store;
mod budget;
mod config;
mod error;
mod fake;
pub mod help;
mod inbound;
pub mod keyword;
mod live;
pub mod optout;
mod outbox;
mod provider;
pub mod seal;
mod send;
mod setup;
mod setup_apply;
mod setup_error;
mod setup_fake;
mod setup_plan;
mod setup_store;
pub mod sig;
mod sms;
mod state;
pub mod twilio;
mod twilio_provider;
pub mod twilio_sig;
mod web;
mod web_a2p;
mod web_admin;
mod web_creds;
mod web_gate;
mod web_help;
mod web_hook;
mod web_host;
mod web_setup;
mod web_twilio;

use lilith_sdk::{MigrationSrc, Plugin};

pub use a2p::{A2p, Stuck as A2pStuck, A2P_SCOPE, STUCK_AFTER_MS};
pub use a2p_error::{A2pError, A2pResult};
pub use a2p_fake::{A2pProvider, FakeA2p, FakeSubmit};
pub use a2p_plan::{dry_run as a2p_dry_run, A2pStep, DryRun};
pub use a2p_store::{Event as A2pEvent, Stored as A2pPlan};
pub use budget::{Budget, SCOPE};
pub use config::{segment_price, Config, PRICE_KEY};
pub use error::{Refusal, SmsError};
pub use fake::{FakeProvider, Recorded};
pub use inbound::{Handled, HookOutcome, Inbound, Webhook};
pub use keyword::Keyword;
pub use live::{Live, Mode};
pub use outbox::{status as outbox_status, Outgoing, Sent};
pub use provider::{label, Call, Pinned, ProviderError, SmsProvider};
pub use seal::Sealer;
pub use setup::{Approval, KeeperApproval, Setup, SETUP_SCOPE};
pub use setup_error::{SetupError, SetupResult};
pub use setup_fake::{FakeCall, FakeSetup, Labelled, Resource, SetupProvider};
pub use setup_plan::{plan as setup_plan, Cost, Plan, Step, StepPlan};
pub use setup_store::Applied;
pub use sms::{system_clock, Clock, Sms};
pub use state::State;
pub use twilio_provider::TwilioProvider;
pub use web::SmsWeb;
pub use web_creds::{CredStatus, KeyMeta};
pub use web_hook::{MAX_HOOK, SIG_HEADER};
pub use web_host::{
    config_from, hook_secret_name, mask, Caller, Host, DEFAULT_HOOK_SECRET, MANAGE_PERM,
};

/// Migration plugin id (tables start with `sms_`).
pub const PLUGIN: &str = "sms";

/// The plugin, unwired: migrations, settings schema and `/ping` (manifest and contract
/// checks). The host mounts [`SmsWeb`] instead.
#[derive(Debug, Default, Clone, Copy)]
pub struct SmsPlugin;

impl Plugin for SmsPlugin {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        let sql = [
            include_str!("../migrations/0001_init.sql"),
            include_str!("../migrations/0002_sealed_numbers.sql"),
            include_str!("../migrations/0003_setup.sql"),
            include_str!("../migrations/0004_a2p.sql"),
            include_str!("../migrations/0005_a2p_claim.sql"),
            include_str!("../migrations/0006_a2p_recon.sql"),
        ];
        let v = (1u32..).zip(sql);
        v.map(|(version, sql)| MigrationSrc { version, sql })
            .collect()
    }
    fn settings_schema(&self) -> Option<&'static str> {
        Some(include_str!("../settings.schema.json"))
    }
    fn routes(&self) -> Option<axum::Router> {
        Some(web::ping())
    }
}
