//! One hop on the wire: a single request/response with no redirect following.
//! The body is streamed and cut at the capability's byte cap.

use std::time::Duration;

use reqwest::header::HeaderValue;
use reqwest::{Client, Method, Url};

use crate::error::EgressError;
use crate::policy::Capability;
use crate::secret_form::SecretForm;
use crate::secret_hdr::SecretHeader;

/// An outbound request as callers describe it. Vault values ride in `secrets`
/// (zeroized on drop, redacted in Debug), never in `headers`; so no `Clone`.
#[derive(Debug)]
pub struct Request {
    pub capability: String,
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    secrets: Vec<SecretHeader>,
    pub(crate) form: Option<SecretForm>,
}

impl Request {
    pub fn get(capability: &str, url: &str) -> Self {
        Self {
            capability: capability.to_string(),
            method: Method::GET,
            url: url.to_string(),
            headers: Vec::new(),
            body: None,
            secrets: Vec::new(),
            form: None,
        }
    }

    /// Add a header whose value came from the vault under `ref_name`.
    pub fn secret_header(mut self, name: &str, ref_name: &str, value: &str) -> Self {
        self.secrets.push(SecretHeader::new(name, ref_name, value));
        self
    }

    /// Add `Authorization`-style `Bearer <token>`; the vault holds the raw token (V2-07d).
    pub fn secret_bearer(mut self, name: &str, ref_name: &str, token: &str) -> Self {
        self.secrets
            .push(SecretHeader::bearer(name, ref_name, token));
        self
    }

    /// The secret headers (redacted in Debug; `expose` only at the wire).
    pub fn secrets(&self) -> &[SecretHeader] {
        &self.secrets
    }

    /// Drop (and zeroize) every secret header and a secret form: on a cross-host redirect.
    pub(crate) fn drop_secrets(&mut self) {
        self.secrets.clear();
        self.form = None;
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    pub fn body(mut self, method: Method, bytes: Vec<u8>) -> Self {
        self.method = method;
        self.body = Some(bytes);
        self
    }
}

/// A completed response (final hop). Header names are lowercase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Send one hop through the guarded client and read at most `cap.max_bytes`, all
/// within `left` (what remains of the call's total deadline).
pub(crate) async fn live(
    client: &Client,
    req: &Request,
    url: &Url,
    cap: &Capability,
    left: Duration,
) -> Result<Response, EgressError> {
    let mut rb = client
        .request(req.method.clone(), url.clone())
        .timeout(left);
    for (k, v) in &req.headers {
        rb = rb.header(k.as_str(), v.as_str());
    }
    for s in &req.secrets {
        let mut v = HeaderValue::from_str(s.expose()).map_err(|_| {
            EgressError::Network(format!("secret header {:?} unusable", s.header()))
        })?;
        v.set_sensitive(true);
        rb = rb.header(s.header(), v);
    }
    if let Some(f) = &req.form {
        rb = rb.body(f.encode().to_vec());
    } else if let Some(b) = &req.body {
        rb = rb.body(b.clone());
    }
    let mut resp = rb.send().await.map_err(EgressError::from_reqwest)?;
    if resp.content_length().is_some_and(|n| n > cap.max_bytes) {
        return Err(EgressError::TooLarge(cap.max_bytes));
    }
    let status = resp.status().as_u16();
    let headers = resp
        .headers()
        .iter()
        .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
        .collect();
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(EgressError::from_reqwest)? {
        if (body.len() + chunk.len()) as u64 > cap.max_bytes {
            return Err(EgressError::TooLarge(cap.max_bytes));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Response {
        status,
        url: url.to_string(),
        headers,
        body,
    })
}
