//! The host port for the routes: who is calling (session, CSRF and step-up from the
//! head), live RBAC, the settings read live, the kernel rate limit, the webhook secret
//! (a vault secret named in settings), the public mount URL the provider signs, the
//! provider, the ledger and the number sealer. The plugin never reads sessions, the vault or settings rows.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::HeaderMap;
use serde_json::Value;

use crate::{A2pProvider, Budget, Config, CredStatus, Inbound, Sealer, SetupProvider, SmsProvider};

/// The permission behind every admin route (plugin.toml; admin, owner `*`).
pub const MANAGE_PERM: &str = "sms.manage";
/// The settings key naming the vault secret that signs webhooks.
pub const HOOK_SECRET_KEY: &str = "hook_secret";
/// Default vault secret name; any configured name must start with `sms/`.
pub const DEFAULT_HOOK_SECRET: &str = "sms/hook_token";

/// The signed-in caller, resolved by the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: String,
    pub csrf_ok: bool,
    /// A passkey step-up within the host's window (5 minutes).
    pub stepped_up: bool,
}

/// Host services for the routes.
pub trait Host: Send + Sync {
    /// The signed-in member, `None` without a live session.
    fn who(&self, head: &HeaderMap) -> Option<Caller>;
    /// Does `member` hold `perm` right now (RBAC read live, never a token)?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// The newest saved settings JSON for the plugin, read on every request.
    fn settings(&self) -> Option<String>;
    /// The kernel token bucket for the webhooks: `Err(ms)` = 429.
    fn throttle(&self, req: &Request) -> Result<(), u64>;
    /// HMAC-SHA256 of `msg` under vault secret `name`, computed in the vault (the key
    /// never enters the plugin). `None` when unset, ungranted or unreadable: refused.
    fn hmac_sha256(&self, name: &str, msg: &[u8]) -> Option<[u8; 32]>;
    /// HMAC-SHA1 of `msg` under the Twilio auth token named `name`, in the vault (MSG-03).
    /// Default `None`: not wired, every Twilio webhook is refused.
    fn hmac_sha1(&self, _name: &str, _msg: &[u8]) -> Option<[u8; 20]> {
        None
    }
    /// MSG-03 business hook for a verified inbound text, after STOP/START landed (a panic or
    /// `Err` never undoes the opt-out). lilithd threads it into the sender's booking.
    fn on_inbound(&self, _msg: &Inbound) -> Result<(), String> {
        Ok(())
    }
    /// Absolute URL of the plugin mount the provider calls (`https://<domain>/p/sms`).
    fn base(&self) -> String;
    /// The provider (lilithd: none wired yet, every call refused).
    fn provider(&self) -> Arc<dyn SmsProvider>;
    /// The cost ledger every send reserves on ($0 cap by default).
    fn budget(&self) -> Arc<dyn Budget>;
    /// Seals numbers at rest (lilithd: the vault's `seal:numbers` handle).
    fn sealer(&self) -> Arc<dyn Sealer>;
    /// The setup wizard's registration provider; `None` = not wired (409 keeper_only).
    fn setup_provider(&self) -> Option<Arc<dyn SetupProvider>> {
        None
    }
    /// The A2P wizard's submission provider; `None` = not wired (409 keeper_only).
    fn a2p_provider(&self) -> Option<Arc<dyn A2pProvider>> {
        None
    }
    /// The credential status (L1-06) from settings and vault metadata, never a key value.
    fn credentials(&self) -> CredStatus {
        CredStatus::default()
    }
}

/// Settings JSON -> [`Config`]: each known key overrides the default; anything missing,
/// out of range or malformed keeps it. The price is never a setting: it comes from the
/// one price table (`sms.segment`).
pub fn config_from(json: Option<&str>) -> Config {
    let mut c = Config::default();
    let Some(v) = json.and_then(|j| serde_json::from_str::<Value>(j).ok()) else {
        return c;
    };
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
    let int = |k: &str| v.get(k).and_then(Value::as_i64);
    if let Some(s) = text("instance").filter(|s| crate::label(s, "x").is_ok()) {
        c.instance = s;
    }
    if let Some(s) = text("account") {
        c.account = s.trim().to_owned();
    }
    if let Some(n) = int("tz_offset_min").and_then(|n| i32::try_from(n).ok()) {
        c.tz_offset_min = n.clamp(-720, 840);
    }
    let minute = |k: &str| {
        int(k)
            .and_then(|n| u16::try_from(n).ok())
            .filter(|n| *n < 1440)
    };
    c.quiet_start_min = minute("quiet_start_min").unwrap_or(c.quiet_start_min);
    c.quiet_end_min = minute("quiet_end_min").unwrap_or(c.quiet_end_min);
    if let Some(n) = int("day_cap").and_then(|n| u32::try_from(n).ok()) {
        c.day_cap = n.min(100_000);
    }
    c
}

/// The vault secret name for webhook signatures: the setting if it is an `sms/` name,
/// else the default (a setting can never point the check at another plugin's secret).
pub fn hook_secret_name(json: Option<&str>) -> String {
    let v = json.and_then(|j| serde_json::from_str::<Value>(j).ok());
    let name = v
        .as_ref()
        .and_then(|v| v.get(HOOK_SECRET_KEY))
        .and_then(Value::as_str);
    let ok = |n: &&str| {
        n.len() <= 64
            && n.strip_prefix("sms/").is_some_and(|r| {
                !r.is_empty()
                    && r.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            })
    };
    name.filter(ok).unwrap_or(DEFAULT_HOOK_SECRET).to_owned()
}

/// A number as responses and audit rows show it: `***` + the last four digits.
pub fn mask(number: &str) -> String {
    let tail: String = number.chars().rev().take(4).collect();
    format!("***{}", tail.chars().rev().collect::<String>())
}
