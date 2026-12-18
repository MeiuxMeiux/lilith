//! `POST /contact` (throttled by the host; the bot check guards the write): form-encoded
//! (no JS, answers `303` to `#contact-sent` or `?contact_error=<status>#contact` on the
//! page it came from: the form's own `back` path, else the Referer) or JSON (`202
//! {"ok":true}` or the typed refusal). Spam and traps always look accepted. A real
//! submission is stored, then delivered through the host.

use axum::extract::{Request, State};
use axum::http::request::Parts;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;
use lilith_anansi::Verdict;
use serde_json::json;

use super::deliver::Contact;
use crate::web::{failed, js, St};
use crate::web_gate::public_in;
use crate::{IntakeError, NewInquiry};

/// Largest contact body.
pub const MAX_CONTACT_BODY: usize = 16 * 1024;
const SOURCE: &str = "site:contact";

async fn contact(State(s): State<St>, req: Request) -> Response {
    let (parts, f, form) = match public_in(&s, req, MAX_CONTACT_BODY, true).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let verdict = s.host.bot(&parts, &f.0);
    let spam = matches!(verdict, Verdict::Spam | Verdict::Tarpit);
    let res = Contact::read(|k| f.get(k)).map_err(IntakeError::Invalid);
    let res = res.and_then(|c| {
        let n = NewInquiry {
            contact: &c.email,
            need: &c.text(),
            source: SOURCE,
        };
        let id = s.intake.submit(&n, verdict)?;
        Ok((c, id))
    });
    if let Ok((c, id)) = &res {
        if !spam {
            let c = Contact {
                flagged: verdict == Verdict::Suspect,
                inquiry: id.to_string(),
                ..c.clone()
            };
            // Kept as an inquiry either way; a mailbox failure never loses the message.
            let _ = s.host.deliver(&c);
        }
    }
    let refused = res.as_ref().err().filter(|_| !spam);
    if form {
        return back(&parts, f.get("back"), refused.map(|e| failed(e).status()));
    }
    match refused {
        None => js(StatusCode::ACCEPTED, &json!({ "ok": true })),
        Some(e) => failed(e),
    }
}

/// `303` back to the form's page: sent, or the refusal's status.
fn back(head: &Parts, to: Option<&str>, refused: Option<StatusCode>) -> Response {
    let p = crate::request::form::origin_path(head, to);
    let to = match refused {
        None => format!("{p}#contact-sent"),
        Some(c) => format!("{p}?contact_error={}#contact", c.as_u16()),
    };
    let mut res = StatusCode::SEE_OTHER.into_response();
    if let Ok(v) = HeaderValue::from_str(&to) {
        res.headers_mut().insert(header::LOCATION, v);
    }
    res
}

/// The public contact route.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/contact", post(contact))
        .with_state(st)
}

#[cfg(test)]
mod tests {
    #[test]
    fn back_field_beats_referer() {
        let (mut head, _) = axum::http::Request::new(()).into_parts();
        let h = axum::http::HeaderValue::from_static;
        head.headers.insert("host", h("n.test"));
        head.headers.insert("referer", h("http://n.test/other"));
        let at = |b| {
            super::back(&head, b, None).headers()["location"]
                .to_str()
                .unwrap()
                .to_string()
        };
        assert_eq!(at(Some("/contact")), "/contact#contact-sent");
        assert_eq!(at(Some("//evil.test")), "/other#contact-sent");
    }
}
