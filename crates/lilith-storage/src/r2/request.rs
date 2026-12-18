//! SigV4-signed request building and the single send path through egress.

use lilith_egress::{Method, Request, Response};

use super::{errors, sigv4, R2Store};
use crate::{ObjectKey, OpClass, Result};

impl R2Store {
    /// Build the signed request for one call (no I/O besides the vault derivation).
    pub fn signed(&self, s: Call<'_>) -> Result<Request> {
        let path = format!(
            "/{}/{}",
            self.cfg.bucket,
            sigv4::uri_encode(s.key.as_str(), true)
        );
        let query = sigv4::canonical_query(&s.query);
        let url = match query.is_empty() {
            true => format!("https://{}{path}", self.cfg.host),
            false => format!("https://{}{path}?{query}", self.cfg.host),
        };
        let body = s.body.unwrap_or_default();
        let payload = sigv4::sha256_hex(&body);
        let amz = sigv4::amz_date((self.clock)());
        let scope = sigv4::scope(&amz[..8], &self.cfg.region, "s3");
        let mut headers = vec![
            ("x-amz-content-sha256".to_string(), payload.clone()),
            ("x-amz-date".to_string(), amz.clone()),
        ];
        headers.extend(s.headers);
        let mut to_sign = headers.clone();
        to_sign.push(("host".into(), self.cfg.host.clone()));
        let key = self.creds.signing_key(&amz[..8], &self.cfg.region, "s3")?;
        let c = sigv4::Canonical {
            method: s.method.as_str(),
            path: &path,
            query: &s.query,
            headers: &to_sign,
            payload_sha256: &payload,
        };
        let (signed, sig) = sigv4::signature(&c, &amz, &scope, key.bytes());
        let auth = sigv4::authorization(self.creds.access_key_id(), &scope, &signed, &sig);
        let mut req =
            Request::get(&self.cfg.capability_name(s.class), &url).header("authorization", &auth);
        req.method = s.method;
        req.headers.extend(headers);
        req.body = (!body.is_empty() || req.method == Method::PUT || req.method == Method::POST)
            .then_some(body);
        Ok(req)
    }

    pub(super) async fn call(&self, s: Call<'_>) -> Result<Response> {
        let req = self.signed(s)?;
        self.egress.send(req).await.map_err(errors::from_egress)
    }
}

/// One S3 call before signing.
#[derive(Debug)]
pub struct Call<'a> {
    pub class: OpClass,
    pub method: Method,
    pub key: &'a ObjectKey,
    pub query: Vec<(String, String)>,
    /// Extra headers to send and sign (lowercase names).
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}
