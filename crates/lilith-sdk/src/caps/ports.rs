//! Host ports: the sdk names the contracts, the host (kernel) wires the real crates in.
//! `Ctx` checks grants before any port call, so a port only sees granted requests.

use std::future::Future;
use std::pin::Pin;

/// Append-only audit (kernel `audit::append`). `data` is a JSON document.
pub trait AuditSink: Send + Sync {
    fn append(&self, actor: &str, action: &str, target: &str, data: &str) -> Result<(), String>;
}

/// Named-secret lookup. Yields an opaque handle (the vault's `SecretHandle`); this
/// trait has no method that returns secret bytes, and neither may an implementor's
/// handle type expose them.
pub trait SecretPort: Send + Sync {
    type Handle;
    fn handle(&self, name: &str) -> Result<Self::Handle, String>;
    /// The vault's sealing port, when this host has one (M8-04b). It hangs off the
    /// secret port because both are the vault; `Ctx::seal` reaches it only after the
    /// `seal:<purpose>` grant check.
    fn seals(&self) -> Option<&dyn SealPort> {
        None
    }
}

/// Seal/open/MAC under a key derived per plugin and purpose (vault-held, never exported).
/// `plugin` comes from the `Ctx` grants, never from the plugin. Errors carry no key bytes.
pub trait SealPort: Send + Sync {
    fn seal(&self, plugin: &str, purpose: &str, plain: &[u8]) -> Result<Vec<u8>, String>;
    /// Plaintext of a blob sealed for exactly this plugin and purpose; zeroize it after use.
    fn open(&self, plugin: &str, purpose: &str, sealed: &[u8]) -> Result<Vec<u8>, String>;
    /// Keyed 32-byte MAC (separate key from sealing); `domain` separates uses.
    fn mac(
        &self,
        plugin: &str,
        purpose: &str,
        domain: &str,
        data: &[u8],
    ) -> Result<[u8; 32], String>;
}

/// An outbound request a plugin asks the host to send through `lilith-egress`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// Declared capability this call is made under (egress policy key).
    pub capability: String,
    /// `GET`, `POST`, ...
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

impl HttpRequest {
    pub fn get(capability: &str, url: &str) -> Self {
        Self {
            capability: capability.into(),
            method: "GET".into(),
            url: url.into(),
            headers: Vec::new(),
            body: None,
        }
    }
}

/// The final response the egress layer returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// Boxed future returned by [`EgressPort::send`].
pub type HttpFuture<'a> = Pin<Box<dyn Future<Output = Result<HttpResponse, String>> + Send + 'a>>;

/// `lilith-egress` behind a trait. Implementors must not use any other HTTP client.
pub trait EgressPort: Send + Sync {
    fn send(&self, req: HttpRequest) -> HttpFuture<'_>;
}

/// Object storage per bucket (`lilith-storage::ObjectStore`); deliberately no list.
pub trait BucketPort: Send + Sync {
    fn put(&self, bucket: &str, key: &str, bytes: &[u8]) -> Result<(), String>;
    fn get(&self, bucket: &str, key: &str) -> Result<Vec<u8>, String>;
    fn head(&self, bucket: &str, key: &str) -> Result<Option<u64>, String>;
}

/// The host's ports handed to [`crate::caps::Ctx::new`].
pub struct Ports<'a, H> {
    pub audit: &'a dyn AuditSink,
    pub secrets: &'a dyn SecretPort<Handle = H>,
    pub egress: &'a dyn EgressPort,
    pub buckets: &'a dyn BucketPort,
}

impl<H> std::fmt::Debug for Ports<'_, H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Ports { .. }")
    }
}
