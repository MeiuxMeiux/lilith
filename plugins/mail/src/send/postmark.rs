//! Postmark `POST /email` shape. The request carries a secret *reference*, never the
//! token: the plugin proves its grant by taking the vault's opaque handle, and the
//! host's egress port resolves `lilith-secret-ref:<name>` inside the vault boundary.

use lilith_sdk::caps::{HttpRequest, HttpResponse};

use super::outbox::Message;
use super::{HOST, SECRET_REF, TOKEN_SECRET};

/// Postmark single-send endpoint.
pub fn url() -> String {
    format!("https://{HOST}/email")
}

/// Build the egress request for one message under its stream's capability. `to` is the
/// opened recipient; `headers` were checked by [`super::headers::wire`] and go out as
/// Postmark `Headers: [{Name, Value}]` (`Reply-To` goes in Postmark's `ReplyTo` field).
pub fn request(m: &Message, to: &str, headers: &[(String, String)]) -> HttpRequest {
    let mut body = serde_json::json!({
        "From": m.from,
        "To": to,
        "Subject": m.subject,
        "TextBody": m.text,
        "MessageStream": m.stream.postmark_id(),
    });
    if let Some(h) = &m.html {
        body["HtmlBody"] = serde_json::Value::String(h.clone());
    }
    if let Some((_, v)) = headers.iter().find(|(n, _)| n == "Reply-To") {
        body["ReplyTo"] = serde_json::Value::String(v.clone());
    }
    let rest: Vec<_> = headers.iter().filter(|(n, _)| n != "Reply-To").collect();
    if !rest.is_empty() {
        let hs: Vec<_> = rest
            .iter()
            .map(|(n, v)| serde_json::json!({ "Name": n, "Value": v }))
            .collect();
        body["Headers"] = serde_json::Value::Array(hs);
    }
    HttpRequest {
        capability: m.stream.capability().into(),
        method: "POST".into(),
        url: url(),
        headers: vec![
            ("Accept".into(), "application/json".into()),
            ("Content-Type".into(), "application/json".into()),
            (
                "X-Postmark-Server-Token".into(),
                format!("{SECRET_REF}{TOKEN_SECRET}"),
            ),
        ],
        body: Some(body.to_string().into_bytes()),
    }
}

/// What a Postmark response means for the outbox row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Accepted; Postmark's MessageID.
    Sent(String),
    /// Rejected for this message (bad address, inactive recipient, ...): do not retry.
    Rejected(String),
    /// Server-side or rate-limit trouble: retry later.
    Transient(String),
}

/// Classify a response. Postmark answers 200 with `ErrorCode: 0` on success,
/// 422 with a non-zero `ErrorCode` for message errors, 429/5xx when busy.
pub fn outcome(r: &HttpResponse) -> Outcome {
    let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
    let code = v["ErrorCode"].as_i64();
    let msg = v["Message"].as_str().unwrap_or("").to_string();
    match r.status {
        200 if code == Some(0) => match v["MessageID"].as_str() {
            Some(id) if !id.is_empty() => Outcome::Sent(id.to_string()),
            _ => Outcome::Transient("200 without MessageID".into()),
        },
        429 | 500..=599 => Outcome::Transient(format!("http {}: {msg}", r.status)),
        s => Outcome::Rejected(format!("http {s} code {}: {msg}", code.unwrap_or(-1))),
    }
}
