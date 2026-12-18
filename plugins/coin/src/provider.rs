//! The provider contract: `POST <base>/api/keys/repoint` with JSON `{id, destination}`
//! and `Authorization: Bearer lilith-secret-ref:<token>` (the host swaps in the vault
//! value inside its boundary), answered `{ok: true, destination}`. Any other status,
//! shape, or a destination other than the one asked for is an error, and nothing is
//! stored.

use lilith_sdk::caps::{HttpRequest, HttpResponse};
use serde_json::{json, Value};

use crate::{Coin, Error, Result, CAP_REPOINT};

/// `Authorization` value the host turns into `Bearer <vault value>`.
pub const BEARER_REF: &str = "Bearer lilith-secret-ref:";
/// Largest answer read.
pub const MAX_ANSWER: usize = 16 * 1024;

/// The repoint endpoint under a provider base URL.
pub fn endpoint(base: &str) -> String {
    format!("{}/api/keys/repoint", base.trim_end_matches('/'))
}

/// The request for `coin` to point at `dest` (already checked); show-only refuses.
pub fn request(coin: &Coin, dest: &str) -> Result<HttpRequest> {
    let token = coin.token.as_deref().ok_or(Error::ShowOnly)?;
    let body = json!({"id": coin.key_id, "destination": dest}).to_string();
    Ok(HttpRequest {
        capability: CAP_REPOINT.into(),
        method: "POST".into(),
        url: endpoint(&coin.provider),
        headers: vec![
            ("Content-Type".into(), "application/json".into()),
            ("Accept".into(), "application/json".into()),
            ("Authorization".into(), format!("{BEARER_REF}{token}")),
        ],
        body: Some(body.into_bytes()),
    })
}

/// The destination the provider confirmed, which must equal `asked`.
pub fn confirmed(res: &HttpResponse, asked: &str) -> Result<String> {
    if res.status != 200 {
        return Err(Error::Status(res.status));
    }
    if res.body.len() > MAX_ANSWER {
        return Err(Error::Shape("answer too large"));
    }
    let v: Value = serde_json::from_slice(&res.body).map_err(|_| Error::Shape("not json"))?;
    if v["ok"] != Value::Bool(true) {
        return Err(Error::Shape("ok is not true"));
    }
    match v["destination"].as_str() {
        Some(d) if d == asked => Ok(d.to_string()),
        Some(_) => Err(Error::Shape("provider kept a different destination")),
        None => Err(Error::Shape("no destination")),
    }
}
