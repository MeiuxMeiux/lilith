//! Vault key probe for the mail Postmark token (W1-08): "Test this key" makes one cheap,
//! free GET to Postmark's `/server` endpoint with the stored token in the
//! `X-Postmark-Server-Token` header, placed inside the vault's `use_secret` boundary. A
//! 2xx means the key works; the provider's body is never echoed to the caller. Replay
//! fixtures stand in for the network in tests, and the call is ledgered at $0.

use std::collections::HashMap;
use std::sync::Arc;

use lilith_egress::Request;
use lilith_plugin_mail::send::{HOST, TOKEN_SECRET};
use lilith_vault::api::Probe;

/// Free egress capability for the Postmark key probe (GET `/server`, host = Postmark).
pub const CAP_PROBE: &str = "mail:probe";

/// Tests the Postmark server token with a `GET /server` whoami.
struct PostmarkProbe;

impl Probe for PostmarkProbe {
    fn request(&self, secret: &[u8]) -> Request {
        Request::get(CAP_PROBE, &format!("https://{HOST}/server"))
            .header("Accept", "application/json")
            .header(
                "X-Postmark-Server-Token",
                String::from_utf8_lossy(secret).as_ref(),
            )
    }
}

/// The vault probes this build wires: the Postmark token's "Test this key".
pub fn probes() -> HashMap<String, Arc<dyn Probe>> {
    let mut m: HashMap<String, Arc<dyn Probe>> = HashMap::new();
    m.insert(TOKEN_SECRET.to_string(), Arc::new(PostmarkProbe));
    m
}
