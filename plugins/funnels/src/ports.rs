//! Host ports. The plugin never holds a key, sends mail or reads a session cookie
//! itself; the host mount (F8-07) supplies these, read live per request.

use std::net::IpAddr;

use axum::http::HeaderMap;

/// Bot check on a public form (anansi in lilithd). `form` is the posted fields.
pub trait BotCheck: Send + Sync {
    /// Fresh hidden fields (time token, nonce, proof of work) for the capture form.
    fn fields(&self) -> Vec<(String, String)>;
    /// True when the request may proceed as a person; `ip` is the trusted-proxy client.
    fn human(&self, ip: Option<IpAddr>, form: &[(String, String)]) -> bool;
}

/// Mail list subscribe. The host runs the double opt-in; with no mail key the
/// confirmation stays queued. `consent` is the text the visitor agreed to.
pub trait MailList: Send + Sync {
    fn subscribe(&self, list: &str, email: &str, consent: &str) -> Result<(), String>;
}

/// Sessions and live RBAC.
pub trait Session: Send + Sync {
    /// The signed-in member id.
    fn who(&self, head: &HeaderMap) -> Option<String>;
    /// Does `member` hold `perm` right now (checked in the database)?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// Did this session pass a passkey step-up within the last five minutes? Default
    /// false: a host that does not answer refuses every step-up route (fail closed).
    fn stepped_up(&self, _head: &HeaderMap) -> bool {
        false
    }
}

/// The vault's per-plugin seal (`seal:funnels`).
pub trait Sealer: Send + Sync {
    /// Encrypt (fresh nonce each call).
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String>;
    /// Decrypt and authenticate; any mismatch is an error.
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String>;
    /// Keyed 32-byte MAC, stable for this key; `domain` separates uses.
    fn mac(&self, domain: &str, data: &[u8]) -> Result<[u8; 32], String>;
}
