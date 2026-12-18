//! MSG-01: the Twilio Messages API wire shape. `POST /2010-04-01/Accounts/{AC}/Messages.json`
//! as a form (`To`, `Body`, then `MessagingServiceSid` or `From`), under the [`SCOPE`] egress
//! capability. The request carries a secret *reference* for `Authorization`, never the
//! credential: the vault value is the whole header (`Basic base64(sid:token)`), resolved by
//! the host's egress port inside the vault boundary.

use lilith_sdk::caps::{HttpRequest, HttpResponse};

use crate::budget::SCOPE;
use crate::provider::ProviderError;

/// The only host the provider talks to.
pub const HOST: &str = "api.twilio.com";
/// `lilith-secret-ref:` (whole-value form; the vault holds `Basic <b64>`).
pub const SECRET_REF: &str = "lilith-secret-ref:";

/// Where a labelled sender's messages come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sender {
    /// A Messaging Service (`MG` + 32 hex): Twilio picks the number from its pool.
    Service(String),
    /// One E.164 number (`+` and 8-15 digits).
    From(String),
}

fn sid(s: &str, prefix: &str) -> bool {
    s.len() == 34 && s.starts_with(prefix) && s[2..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// `+` then 8-15 digits.
pub fn e164(s: &str) -> bool {
    s.strip_prefix('+')
        .is_some_and(|d| (8..=15).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()))
}

impl Sender {
    /// A checked sender (`MG…` service or an E.164 number).
    pub fn parse(s: &str) -> Option<Self> {
        if sid(s, "MG") {
            return Some(Self::Service(s.into()));
        }
        e164(s).then(|| Self::From(s.into()))
    }
}

/// True for a well-formed Account SID (`AC` + 32 hex).
pub fn account_sid(s: &str) -> bool {
    sid(s, "AC")
}

/// The Messages endpoint of `account`.
pub fn url(account: &str) -> String {
    format!("https://{HOST}/2010-04-01/Accounts/{account}/Messages.json")
}

/// The egress request for one message; `secret` names the vault entry holding the header.
pub fn request(account: &str, secret: &str, from: &Sender, to: &str, body: &str) -> HttpRequest {
    let mut f = form_urlencoded::Serializer::new(String::new());
    f.append_pair("To", to).append_pair("Body", body);
    match from {
        Sender::Service(mg) => f.append_pair("MessagingServiceSid", mg),
        Sender::From(n) => f.append_pair("From", n),
    };
    HttpRequest {
        capability: SCOPE.into(),
        method: "POST".into(),
        url: url(account),
        headers: vec![
            ("Accept".into(), "application/json".into()),
            (
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            ),
            ("Authorization".into(), format!("{SECRET_REF}{secret}")),
        ],
        body: Some(f.finish().into_bytes()),
    }
}

/// Read a Twilio answer: 201 with an `SM…`/`MM…` sid on `account` = the message id; anything
/// else is `Failed("twilio <status> <code>: <message>")` (code 21610 = the recipient replied
/// STOP; 20003 = bad credential; 20429/429/5xx = busy, the outbox may retry).
pub fn outcome(account: &str, r: &HttpResponse) -> Result<String, ProviderError> {
    let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap_or_default();
    if r.status == 201 {
        let id = v["sid"].as_str().unwrap_or("");
        if !(sid(id, "SM") || sid(id, "MM")) {
            return Err(ProviderError::Failed(
                "twilio 201 without a message sid".into(),
            ));
        }
        if v["account_sid"].as_str() != Some(account) {
            return Err(ProviderError::AccountMismatch);
        }
        return Ok(id.into());
    }
    let code = v["code"].as_i64().unwrap_or(-1);
    let msg: String = v["message"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(200)
        .collect();
    Err(ProviderError::Failed(format!(
        "twilio {} {code}: {msg}",
        r.status
    )))
}
