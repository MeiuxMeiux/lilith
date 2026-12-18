//! BETA-PL-05: tell the kernel plugin gate who is calling. For a request with a live
//! session (resolved by the session layer, which must run first) insert
//! [`lilith_kernel::plugins::Caller`]; `csrf_ok` uses the same constant-time check the
//! plugin Hosts use (`x-csrf-token` against the presented cookie's token). No session,
//! no `Caller`: the gate then refuses every route the manifest does not list as public.

use axum::extract::Request;
use axum::http::header;
use axum::middleware::Next;
use axum::response::Response;
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Session, CSRF_HEADER};
use lilith_kernel::plugins::Caller;

/// `axum::middleware::from_fn` body; layer it inside the session layer.
pub async fn layer(mut req: Request, next: Next) -> Response {
    if req.extensions().get::<Session>().is_some() {
        let h = req.headers();
        let token = h
            .get_all(header::COOKIE)
            .iter()
            .find_map(|v| v.to_str().ok().and_then(from_cookie_header));
        let sent = h.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        let csrf_ok = match (token, sent) {
            (Some(t), Some(c)) => ct_eq(c, &csrf_for(t)),
            _ => false,
        };
        req.extensions_mut().insert(Caller { csrf_ok });
    }
    next.run(req).await
}
