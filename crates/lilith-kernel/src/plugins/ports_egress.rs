//! Secret-ref swap (V2-07b/d): a value of exactly `lilith-secret-ref:<name>` (wire: vault
//! value) or `Bearer lilith-secret-ref:<name>` (wire: `Bearer <raw token>`) for a granted
//! name. Anything else around a ref, or a bad grant/value: refused, audited, nothing sent.

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;

use lilith_egress::{parse_ref, RefForm, Request, BEARER_REF};
use lilith_sdk::caps::{
    AuditSink, EgressPort, HttpFuture, HttpRequest, HttpResponse, DENIED_ACTION,
};
use lilith_sdk::Manifest;
use lilith_vault::{HeaderSecret, Vault, VaultError};

use super::{to_request, EgressHttp};

pub use lilith_egress::SECRET_REF; // the marker plugins send (plugins/mail `SECRET_REF`)

/// Boxed future returned by [`Wire::wire`].
pub type WireFuture<'a> = Pin<Box<dyn Future<Output = Result<HttpResponse, String>> + Send + 'a>>;

/// The last hop before the network: `lilith-egress` in production, a mock in tests.
pub trait Wire: Send + Sync {
    fn wire(&self, req: Request) -> WireFuture<'_>;
}

impl Wire for EgressHttp {
    fn wire(&self, r: Request) -> WireFuture<'_> {
        Box::pin(async move {
            let resp = self.0.send(r).await.map_err(|e| e.to_string())?;
            Ok(HttpResponse {
                status: resp.status,
                headers: resp.headers,
                body: resp.body,
            })
        })
    }
}

/// Why a secret ref was refused. Carries the secret NAME only, never a value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RefDenied {
    #[error("secret ref {0} is not granted to this plugin")]
    Ungranted(String),
    #[error("secret ref {0} is unknown or cleared")]
    Unavailable(String),
    #[error("secret ref {0} is not a valid header value")]
    Unusable(String),
    #[error("secret ref {0}: no vault on this host")]
    NoVault(String),
    #[error("secret ref {0} has other text around it")]
    Malformed(String),
}

/// The egress port for ONE plugin: refs resolved against its grants, then [`Wire`].
#[allow(missing_debug_implementations)] // holds the vault
pub struct SecretEgress<'a> {
    wire: &'a dyn Wire,
    vault: Option<&'a Vault>,
    audit: &'a dyn AuditSink,
    plugin: String,
    secrets: BTreeSet<String>,
}

impl<'a> SecretEgress<'a> {
    /// Scope to the plugin of `m` (its id and `secrets = [..]`).
    pub fn new(
        wire: &'a dyn Wire,
        vault: Option<&'a Vault>,
        audit: &'a dyn AuditSink,
        m: &Manifest,
    ) -> Self {
        Self {
            wire,
            vault,
            audit,
            plugin: m.id.clone(),
            secrets: m.secrets.iter().cloned().collect(),
        }
    }

    /// Move every ref header into a zeroizing secret header, or refuse (audited). The vault
    /// copy is wiped once handed over; the request's copy when egress drops it.
    pub fn resolve(&self, req: HttpRequest) -> Result<Request, RefDenied> {
        let mut r = to_request(req).map_err(|_| RefDenied::Unusable("<method>".into()))?;
        let bad = |h: &(String, String)| parse_ref(&h.1) == RefForm::Malformed;
        if let Some((k, _)) = r.headers.iter().find(|h| bad(h)) {
            let at = format!("<in {}>", k.to_ascii_lowercase());
            return Err(self.deny(RefDenied::Malformed(at)));
        }
        let mut refs = Vec::new();
        r.headers.retain(|(k, v)| match parse_ref(v) {
            RefForm::Whole(n) | RefForm::Bearer(n) => {
                refs.push((k.clone(), n.to_string(), v.starts_with(BEARER_REF)));
                false
            }
            _ => true,
        });
        for (header, name, bearer) in refs {
            let s = self.lookup(&name, bearer).map_err(|d| self.deny(d))?;
            r = match bearer {
                true => r.secret_bearer(&header, &name, s.expose()),
                false => r.secret_header(&header, &name, s.expose()),
            };
        }
        Ok(r)
    }

    fn lookup(&self, name: &str, bearer: bool) -> Result<HeaderSecret, RefDenied> {
        if !self.secrets.contains(name) {
            return Err(RefDenied::Ungranted(name.into()));
        }
        let vault = self.vault.ok_or_else(|| RefDenied::NoVault(name.into()))?;
        let gone = |e: VaultError| match e {
            VaultError::Invalid(_) => RefDenied::Unusable(name.into()),
            _ => RefDenied::Unavailable(name.into()),
        };
        // The vault re-checks the same grant (SEC-V3): no plaintext without it.
        match bearer {
            true => vault.bearer_for(name, &self.secrets).map_err(gone),
            false => vault.header_for(name, &self.secrets).map_err(gone),
        }
    }

    /// One audit row, shaped like `Ctx::deny` (kind `secret-ref`, target by name).
    fn deny(&self, d: RefDenied) -> RefDenied {
        let (RefDenied::Ungranted(n)
        | RefDenied::Unavailable(n)
        | RefDenied::Unusable(n)
        | RefDenied::NoVault(n)
        | RefDenied::Malformed(n)) = &d;
        let target = format!("secret-ref:{n}");
        let data = format!("{{\"kind\":\"secret-ref\",\"reason\":\"{d}\"}}");
        let actor = format!("plugin:{}", self.plugin);
        match self.audit.append(&actor, DENIED_ACTION, &target, &data) {
            Ok(()) => d,
            Err(_) => RefDenied::Unavailable(format!("{target} (audit failed)")),
        }
    }
}

impl EgressPort for SecretEgress<'_> {
    fn send(&self, req: HttpRequest) -> HttpFuture<'_> {
        Box::pin(async move {
            let r = self.resolve(req).map_err(|d| format!("denied: {d}"))?;
            self.wire.wire(r).await
        })
    }
}
