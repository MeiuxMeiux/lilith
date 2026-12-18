//! Host ports: sessions + live RBAC + display names, and the vault seal for `medical`.

use axum::http::HeaderMap;

/// Host services, read live per request.
pub trait Host: Send + Sync {
    /// The signed-in member id.
    fn who(&self, head: &HeaderMap) -> Option<String>;
    /// Does `member` hold `perm` right now?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// A member's display name (staff lists).
    fn name(&self, member: &str) -> Option<String>;
}

/// The vault's per-plugin seal (`seal:medical`); the plugin never holds a key.
pub trait Sealer: Send + Sync {
    /// Encrypt (fresh nonce each call).
    fn seal(&self, plain: &[u8]) -> std::result::Result<Vec<u8>, String>;
    /// Decrypt and authenticate; any mismatch is an error.
    fn open(&self, sealed: &[u8]) -> std::result::Result<Vec<u8>, String>;
    /// Keyed 32-byte MAC, stable for this key; `domain` separates uses.
    fn mac(&self, domain: &str, data: &[u8]) -> std::result::Result<[u8; 32], String>;
}
