//! Admin replies: an HTTP status plus a JSON body, and address masking.

use serde_json::{json, Value};

/// `WWW-Authenticate` value on a step-up refusal (lilith-auth: 5 minute step-up window).
pub const STEP_UP_HINT: &str = "StepUp max_age=300";

/// What an admin call answers. The route turns it into a JSON response.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub body: Value,
}

impl Reply {
    pub fn ok(body: Value) -> Self {
        Self { status: 200, body }
    }

    /// An error reply `{"error": code}` plus optional extra fields.
    pub fn err(status: u16, code: &str, extra: Value) -> Self {
        let mut body = json!({ "error": code });
        if let (Some(b), Value::Object(x)) = (body.as_object_mut(), extra) {
            b.extend(x);
        }
        Self { status, body }
    }

    pub fn sign_in() -> Self {
        Self::err(401, "sign_in_required", Value::Null)
    }
    /// 401 `step_up_required`; the route adds `WWW-Authenticate: StepUp max_age=300`.
    pub fn step_up(extra: Value) -> Self {
        Self::err(401, "step_up_required", extra)
    }
    /// True for a [`Reply::step_up`] answer.
    pub fn wants_step_up(&self) -> bool {
        self.status == 401 && self.body["error"] == "step_up_required"
    }
    pub fn unprocessable(code: &str, extra: Value) -> Self {
        Self::err(422, code, extra)
    }
    pub fn forbidden(code: &str) -> Self {
        Self::err(403, code, Value::Null)
    }
    pub fn bad(code: &str) -> Self {
        Self::err(400, code, Value::Null)
    }
    pub fn not_found() -> Self {
        Self::err(404, "not_found", Value::Null)
    }
    pub fn failed() -> Self {
        Self::err(500, "failed", Value::Null)
    }
}

/// Mask an address: first character of the local part and of the domain only,
/// e.g. `r***@n***`. Anything without `@` becomes `***`.
pub fn mask(addr: &str) -> String {
    let first = |s: &str| s.chars().next().map(String::from).unwrap_or_default();
    match addr.trim().rsplit_once('@') {
        Some((local, domain)) => format!("{}***@{}***", first(local), first(domain)),
        None => "***".into(),
    }
}
