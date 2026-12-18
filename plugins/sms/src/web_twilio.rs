//! MSG-03 `POST /hook/twilio`: Twilio's inbound message webhook. No session, no CSRF: the
//! credential is `X-Twilio-Signature` ([`crate::twilio_sig`]), keyed by the auth token in
//! the vault secret [`TWILIO_TOKEN_SECRET`]. Same order as the other hooks: rate limit
//! (429), size cap (413), signature (403), then STOP/START before any business hook.
//! Answers an empty TwiML `<Response/>`: we never reply from here (Twilio's own opt-out
//! answers STOP/HELP). lilithd computes the tag in the vault (MSG-03b) and threads the
//! text into the sender's booking through [`crate::Host::on_inbound`] (MSG-03c).

use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;

use crate::twilio_sig::TWILIO_HEADER;
use crate::web::{error, St};
use crate::web_hook::{read, refused};
use crate::{SmsError, Webhook};

/// Vault secret holding the Twilio auth token (the HMAC-SHA1 key; never read here).
pub const TWILIO_TOKEN_SECRET: &str = "sms/twilio_auth_token";
/// The empty TwiML answer: acknowledged, no reply sent.
pub const TWIML_EMPTY: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Response/>";

pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/hook/twilio", post(twilio))
        .with_state(st)
}

async fn twilio(State(s): State<St>, req: Request) -> Response {
    let (url, params, sig) = match read(&s, req, "/hook/twilio", TWILIO_HEADER).await {
        Ok(r) => r,
        Err(r) => return r,
    };
    let wh = Webhook {
        url: &url,
        params: &params,
        signature: sig.as_deref(),
    };
    let tag = |m: &[u8]| s.host.hmac_sha1(TWILIO_TOKEN_SECRET, m);
    match s.live().twilio_inbound(&tag, &wh, |m| s.host.on_inbound(m)) {
        Ok(_) => {
            let mut r = (StatusCode::OK, TWIML_EMPTY).into_response();
            let xml = HeaderValue::from_static("text/xml; charset=utf-8");
            r.headers_mut().insert(header::CONTENT_TYPE, xml);
            r
        }
        Err(SmsError::Invalid(_)) => error(StatusCode::UNPROCESSABLE_ENTITY, "sms.invalid"),
        Err(SmsError::Signature(_)) => refused(),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "sms.failed"),
    }
}
