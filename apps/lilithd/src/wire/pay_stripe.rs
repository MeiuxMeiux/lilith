//! Stripe host ports (DD-12). [`StripeWire`] sends a lilith-pay [`Call`] as one egress
//! request under `pay:stripe` ([`stripe_cap`], `api.stripe.com` only): the bearer is
//! looked up by vault NAME here and swapped in at the wire, never logged or returned.
//! [`VaultSigner`] checks webhook tags with the vault's HMAC; the secret never leaves it.
//! The driver is OFF until the owner stores the key ([`config`]); [`status`] is what the
//! admin shows: provider, enabled, test mode, and the vault name it waits for.
//! Grant: only `stripe/*` names. Tests (crates/lilith-pay/tests/stripe_*) replay fixtures.

use lilith_egress::{Capability, EgressError, Method, Request, SecretForm, SECRET_REF};
use lilith_pay::stripe::{key_name, Call, Config, Signer, Wire, CAP, HOSTS, PROVIDER};
use lilith_pay::PayError;
use lilith_vault::Vault;

use super::Wiring;

fn grant(name: &str) -> bool {
    name.starts_with("stripe/")
}

/// Run the egress future (same pattern as the mail and calendar wires).
fn block_on<F: std::future::Future>(f: F) -> Result<F::Output, ()> {
    match tokio::runtime::Handle::try_current() {
        Ok(h) => Ok(h.block_on(f)),
        Err(_) => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map(|rt| rt.block_on(f))
            .map_err(|_| ()),
    }
}

fn fail(msg: &str) -> PayError {
    PayError::new(PROVIDER, msg)
}

/// The `pay:stripe` egress capability (free; Stripe's API host only, 20 s, 1 MiB).
pub fn stripe_cap() -> Capability {
    let cap = Capability::new(CAP, HOSTS);
    cap.timeout(std::time::Duration::from_secs(20))
        .max_bytes(1024 * 1024)
}

/// Is the API key for this mode stored? (Metadata only; the value is never read here.)
pub fn key_set(vault: &Vault, test_mode: bool) -> bool {
    matches!(vault.meta(key_name(test_mode)), Ok(Some(_)))
}

/// The driver config: test mode unless the owner chose live, enabled only with a key.
pub fn config(vault: &Vault, test_mode: bool, success: &str, cancel: &str) -> Config {
    let mut c = Config::off(success, cancel);
    c.test_mode = test_mode;
    c.enabled = key_set(vault, test_mode);
    c
}

/// Admin status card data. Carries names and flags only, never a key or its tail.
pub fn status(vault: &Vault, test_mode: bool) -> serde_json::Value {
    serde_json::json!({
        "provider": "stripe",
        "enabled": key_set(vault, test_mode),
        "test_mode": test_mode,
        "key": key_name(test_mode),
    })
}

/// The egress request for `call`, bearer swapped in from the vault (or refused).
pub fn request(call: &Call, vault: &Vault) -> Result<Request, PayError> {
    if call
        .form
        .iter()
        .any(|(k, v)| k.contains(SECRET_REF) || v.contains(SECRET_REF))
    {
        return Err(fail("secret ref inside a plain field"));
    }
    let key = vault
        .bearer_for(call.key_name, &grant)
        .map_err(|_| PayError::new(lilith_pay::codes::UNCONFIGURED, "stripe key not set"))?;
    let form = call
        .form
        .iter()
        .fold(SecretForm::new(), |f, (k, v)| f.plain(k, v));
    Ok(Request::get(CAP, &call.url)
        .secret_bearer("authorization", call.key_name, key.expose())
        .header("idempotency-key", &call.idempotency_key)
        .secret_form(Method::POST, form))
}

/// Sends Stripe calls through the host egress.
#[derive(Debug, Clone)]
pub struct StripeWire(pub Wiring);

impl Wire for StripeWire {
    fn send(&self, call: &Call) -> Result<(u16, Vec<u8>), PayError> {
        let (_, host) = self.0.get().map_err(|_| fail("host not attached"))?;
        let req = request(call, &host.secrets.0)?;
        match block_on(host.egress.0.send(req)).map_err(|_| fail("runtime"))? {
            Ok(r) => Ok((r.status, r.body)),
            Err(EgressError::Timeout) => Err(fail("timeout")),
            Err(_) => Err(fail("egress refused or failed")),
        }
    }
}

/// Webhook tags from the vault: HMAC-SHA256 keyed by the mode's webhook secret name.
#[derive(Debug, Clone)]
pub struct VaultSigner {
    pub wiring: Wiring,
    pub name: &'static str,
}

impl Signer for VaultSigner {
    fn tag(&self, msg: &[u8]) -> Result<[u8; 32], PayError> {
        let (_, host) = self.wiring.get().map_err(|_| fail("host not attached"))?;
        let vault = &host.secrets.0;
        let unset = |_| PayError::new(lilith_pay::codes::UNCONFIGURED, "webhook secret not set");
        vault
            .hmac_sha256_with(self.name, &grant, msg)
            .map_err(unset)
    }
}
