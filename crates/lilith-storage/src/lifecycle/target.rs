//! The bucket a lifecycle is applied to and its signed `PUT /<bucket>?lifecycle=`.

use std::sync::Arc;

use lilith_egress::{Egress, Method, Request};
use sha2::{Digest, Sha256};

use super::Result;
use crate::r2::{sigv4, R2Config, Sigv4Source};
use crate::{GcsConfig, OpClass};

/// Which rule dialect the bucket speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    R2,
    Gcs,
}

/// One bucket to apply to.
#[derive(Debug)]
pub struct Target {
    pub(super) provider: Provider,
    pub(super) engine: R2Config,
    pub(super) egress: Arc<Egress>,
    creds: Arc<dyn Sigv4Source>,
    clock: fn() -> u64,
}

impl Target {
    /// An R2 bucket; `egress` must have [`R2Config::capabilities`] registered.
    pub fn r2(cfg: &R2Config, egress: Arc<Egress>, creds: Arc<dyn Sigv4Source>) -> Self {
        Self::new(Provider::R2, cfg.clone(), egress, creds)
    }

    /// A GCS bucket (XML API, HMAC interop key).
    pub fn gcs(cfg: &GcsConfig, egress: Arc<Egress>, creds: Arc<dyn Sigv4Source>) -> Self {
        Self::new(Provider::Gcs, cfg.engine(), egress, creds)
    }

    fn new(p: Provider, engine: R2Config, egress: Arc<Egress>, c: Arc<dyn Sigv4Source>) -> Self {
        Self {
            provider: p,
            engine,
            egress,
            creds: c,
            clock: unix_now,
        }
    }

    /// Swap the clock (tests pin the SigV4 date).
    pub fn with_clock(mut self, clock: fn() -> u64) -> Self {
        self.clock = clock;
        self
    }

    pub fn provider(&self) -> Provider {
        self.provider
    }

    /// The signed request that would write `body` (no I/O besides the key derivation).
    pub fn request(&self, body: &str) -> Result<Request> {
        let cfg = &self.engine;
        let path = format!("/{}", cfg.bucket);
        let query = vec![("lifecycle".to_string(), String::new())];
        let url = format!(
            "https://{}{path}?{}",
            cfg.host,
            sigv4::canonical_query(&query)
        );
        let body = body.as_bytes().to_vec();
        let payload = sigv4::sha256_hex(&body);
        let amz = sigv4::amz_date((self.clock)());
        let scope = sigv4::scope(&amz[..8], &cfg.region, "s3");
        let mut headers = vec![
            ("content-type".to_string(), "application/xml".to_string()),
            ("x-amz-content-sha256".to_string(), payload.clone()),
            ("x-amz-date".to_string(), amz.clone()),
        ];
        if self.provider == Provider::R2 {
            let sum = b64(&Sha256::digest(&body));
            headers.push(("x-amz-checksum-sha256".to_string(), sum));
        }
        let mut to_sign = headers.clone();
        to_sign.push(("host".into(), cfg.host.clone()));
        let key = self.creds.signing_key(&amz[..8], &cfg.region, "s3")?;
        let c = sigv4::Canonical {
            method: "PUT",
            path: &path,
            query: &query,
            headers: &to_sign,
            payload_sha256: &payload,
        };
        let (signed, sig) = sigv4::signature(&c, &amz, &scope, key.bytes());
        let auth = sigv4::authorization(self.creds.access_key_id(), &scope, &signed, &sig);
        let mut req =
            Request::get(&cfg.capability_name(OpClass::A), &url).header("authorization", &auth);
        req.method = Method::PUT;
        req.headers.extend(headers);
        req.body = Some(body);
        Ok(req)
    }
}

/// Standard base64 with padding (for the checksum header).
pub(super) fn b64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for ch in bytes.chunks(3) {
        let n = ch
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            let c = if i <= ch.len() {
                A[(n >> (18 - 6 * i) & 63) as usize]
            } else {
                b'='
            };
            out.push(c as char);
        }
    }
    out
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
