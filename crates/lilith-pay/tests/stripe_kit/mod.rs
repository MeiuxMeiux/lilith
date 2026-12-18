//! Shared Stripe test kit: a replaying egress wire (fixtures/egress/stripe/, no network),
//! a local-key signer standing in for the vault's HMAC, and event builders.
#![allow(dead_code)]
use hmac::{KeyInit, Mac};
use lilith_egress::{Capability, Egress, Method, Registry, Request, SecretForm, ZeroCap};
use lilith_pay::stripe::{Call, Config, Signer, CAP, HOSTS};
use lilith_pay::PayError;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

/// Fake test-only webhook secret (never a real key).
pub const WHSEC: &[u8] = b"whsec_nocturne_fake_test_only";
pub const NOW: i64 = 1_765_000_000;

/// Replay never awaits a timer or socket, so a no-op waker polls it to completion.
fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

/// Sends calls through a replay-mode egress; keeps every call for assertions.
#[derive(Debug)]
pub struct ReplayWire {
    egress: Egress,
    pub calls: Mutex<Vec<Call>>,
}

impl ReplayWire {
    /// `set` is a fixture folder under fixtures/egress/stripe/ (`ok`, `declined`).
    pub fn new(set: &str) -> Arc<Self> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/egress/stripe");
        let reg = Registry::new().with(Capability::new(CAP, HOSTS));
        let egress = Egress::replay(reg, Arc::new(ZeroCap), dir.join(set));
        Arc::new(ReplayWire {
            egress,
            calls: Mutex::new(Vec::new()),
        })
    }
    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }
}

impl lilith_pay::stripe::Wire for ReplayWire {
    fn send(&self, call: &Call) -> Result<(u16, Vec<u8>), PayError> {
        self.calls.lock().unwrap().push(call.clone());
        let form = call
            .form
            .iter()
            .fold(SecretForm::new(), |f, (k, v)| f.plain(k, v));
        let req = Request::get(CAP, &call.url)
            .secret_bearer("authorization", call.key_name, "sk_test_nocturne_fake")
            .header("idempotency-key", &call.idempotency_key)
            .secret_form(Method::POST, form);
        let r = block_on(self.egress.send(req))
            .map_err(|e| PayError::new("pay.provider", e.to_string()))?;
        Ok((r.status, r.body))
    }
}

pub struct KeySigner(pub &'static [u8]);

impl Signer for KeySigner {
    fn tag(&self, msg: &[u8]) -> Result<[u8; 32], PayError> {
        let mut m = hmac::Hmac::<sha2::Sha256>::new_from_slice(self.0).expect("key");
        m.update(msg);
        Ok(m.finalize().into_bytes().into())
    }
}

/// A valid `Stripe-Signature` for `body` at `t`.
pub fn sign(body: &str, t: i64) -> String {
    let tag = KeySigner(WHSEC)
        .tag(format!("{t}.{body}").as_bytes())
        .unwrap();
    let hex: String = tag.iter().map(|b| format!("{b:02x}")).collect();
    format!("t={t},v1={hex}")
}

/// A test-mode event body (Nocturne run tickets).
pub fn event(id: &str, kind: &str, obj: &str) -> String {
    format!(
        r#"{{"id":"{id}","object":"event","type":"{kind}","livemode":false,"data":{{"object":{obj}}}}}"#
    )
}

/// A paid checkout.session object for payment `pid`.
pub fn session(pid: &str, cents: i64, cur: &str) -> String {
    format!(
        r#"{{"id":"cs_test_nocturne_0001","object":"checkout.session","client_reference_id":"{pid}","amount_total":{cents},"currency":"{cur}","payment_status":"paid","payment_intent":"pi_test_nocturne_0001"}}"#
    )
}

pub fn config(enabled: bool) -> Config {
    let mut c = Config::off(
        "https://nocturne.example/paid",
        "https://nocturne.example/cart",
    );
    c.enabled = enabled;
    c
}

pub fn usd() -> lilith_pay::Currency {
    lilith_pay::Currency::parse("USD").unwrap()
}

/// Mark `id` captured (4500 USD) as the webhook would.
pub fn capture(l: &lilith_pay::MemLedger, id: &lilith_pay::PaymentId) {
    use lilith_pay::Ledger;
    let mut p = l.get(id).unwrap();
    p.authorize().unwrap();
    p.capture(lilith_pay::Money(4500), usd(), "pi_test_nocturne_0001")
        .unwrap();
    l.update(p).unwrap();
}
