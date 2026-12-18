//! The provider webhooks. No session and no CSRF: the credential is the signature
//! (HMAC-SHA256 over `<base><path>` + sorted form params, [`crate::sig`]) keyed by the
//! vault secret named in settings. Order: kernel rate limit (429), size cap (413), then
//! the signature (403 for unsigned, malformed, tampered or no secret set), and only then
//! is anything read. Inbound commits STOP/START before any business hook.
//! - `POST /hook/inbound` form `from`, `body`: a message from a handset.
//! - `POST /hook/status` form `id`, `status`: a delivery receipt, verified and
//!   acknowledged; sent rows are final, so nothing is rewritten.

use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use serde_json::json;

use crate::web::{error, js, St};
use crate::{sig, SmsError, Webhook};

/// The header carrying the hex signature.
pub const SIG_HEADER: &str = "x-sms-signature";
/// Largest webhook body read.
pub const MAX_HOOK: usize = 8 * 1024;
/// Delivery statuses a receipt may carry.
const STATUSES: [&str; 5] = ["queued", "sent", "delivered", "undelivered", "failed"];

/// A webhook that passed the rate limit and size cap: (url, params, signature).
pub(crate) type Raw = (String, Vec<(String, String)>, Option<String>);

pub(crate) async fn read(
    s: &St,
    req: Request,
    path: &str,
    sig_header: &str,
) -> Result<Raw, Response> {
    if let Err(ms) = s.host.throttle(&req) {
        let mut r = error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
        let secs = ms.div_ceil(1000).max(1).to_string();
        if let Ok(v) = HeaderValue::from_str(&secs) {
            r.headers_mut().insert(header::RETRY_AFTER, v);
        }
        return Err(r);
    }
    let head = req.headers().get(sig_header);
    let sig = head.and_then(|v| v.to_str().ok()).map(str::to_owned);
    let Ok(body) = to_bytes(req.into_body(), MAX_HOOK).await else {
        return Err(error(StatusCode::PAYLOAD_TOO_LARGE, "too_large"));
    };
    let params = form_urlencoded::parse(&body).into_owned().collect();
    Ok((format!("{}{path}", s.host.base()), params, sig))
}

pub(crate) fn refused() -> Response {
    error(StatusCode::FORBIDDEN, "sms.signature")
}

async fn inbound(State(s): State<St>, req: Request) -> Response {
    let (url, params, sig) = match read(&s, req, "/hook/inbound", SIG_HEADER).await {
        Ok(r) => r,
        Err(r) => return r,
    };
    let wh = Webhook {
        url: &url,
        params: &params,
        signature: sig.as_deref(),
    };
    let name = s.secret_name();
    let tag = |m: &[u8]| s.host.hmac_sha256(&name, m);
    match s.live().inbound(&tag, &wh, |m| s.host.on_inbound(m)) {
        Ok(h) => {
            let kw = h.inbound.keyword.map(|k| k.as_str());
            js(StatusCode::OK, &json!({ "ok": true, "keyword": kw }))
        }
        Err(SmsError::Invalid(_)) => error(StatusCode::UNPROCESSABLE_ENTITY, "sms.invalid"),
        Err(SmsError::Signature(_)) => refused(),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "sms.failed"),
    }
}

async fn status(State(s): State<St>, req: Request) -> Response {
    let (url, params, sig) = match read(&s, req, "/hook/status", SIG_HEADER).await {
        Ok(r) => r,
        Err(r) => return r,
    };
    let name = s.secret_name();
    let tag = |m: &[u8]| s.host.hmac_sha256(&name, m);
    if sig::verify(&tag, &url, &params, sig.as_deref()).is_err() {
        return refused();
    }
    let get = |k: &str| params.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let id_ok = get("id").is_some_and(|i| (1..=128).contains(&i.len()));
    if !id_ok || !get("status").is_some_and(|v| STATUSES.contains(&v)) {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "sms.invalid");
    }
    js(StatusCode::OK, &json!({ "ok": true }))
}

/// The webhook routes.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/hook/inbound", post(inbound))
        .route("/hook/status", post(status))
        .with_state(st)
}
