//! Routes under `/p/commerce` (W5-03c), mounted through the host's kernel gate: disabled
//! = 404, rows kept. [`crate::web_shop`] is the public catalog and the guest or member
//! cart; [`crate::web_checkout`] the bot-checked checkout; [`crate::web_mine`] own orders;
//! [`crate::web_admin`] and [`crate::web_orders`] the audited staff writes;
//! [`crate::web_staff`] the staff reads and the admin panels (W5-04a).

use std::fmt;
use std::sync::Arc;

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};
use serde_json::{json, Value};

use crate::web_host::{shop_from, Caller, Host, Shop};
use crate::{Commerce, CommerceError, CommercePlugin, Drivers, Pickup, ShippingManual};

/// Route state: the service (its store handle carries the host's audit sink) and the
/// host port.
#[derive(Clone)]
pub(crate) struct St {
    pub shop: Commerce,
    pub host: Arc<dyn Host>,
}

impl St {
    /// Settings saved right now.
    pub fn live(&self) -> Shop {
        shop_from(self.host.settings().as_deref())
    }

    /// Drivers configured from the live settings.
    pub fn drivers(&self) -> Drivers {
        let flat = self.live().flat_shipping.map(lilith_pay::Money);
        Drivers::new()
            .with(Arc::new(Pickup))
            .with(Arc::new(ShippingManual::new(flat)))
    }

    /// The signed-in caller, or 401.
    pub fn caller(&self, head: &axum::http::HeaderMap) -> Result<Caller, Box<Response>> {
        self.host
            .who(head)
            .ok_or_else(|| Box::new(StatusCode::UNAUTHORIZED.into_response()))
    }
}

/// A JSON response that is never cached.
pub(crate) fn js(code: StatusCode, v: &Value) -> Response {
    let mut r = (code, v.to_string()).into_response();
    let h = r.headers_mut();
    let ct = HeaderValue::from_static("application/json");
    h.insert(header::CONTENT_TYPE, ct);
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// `{"error": code}` with `status`.
pub(crate) fn error(code: StatusCode, err: &str) -> Response {
    js(code, &json!({ "error": err }))
}

/// A library error as a response with a stable code; store failures are a bare 500.
pub(crate) fn failed(e: &CommerceError) -> Response {
    use CommerceError as E;
    let (code, err) = match e {
        E::Unknown { .. } => (StatusCode::NOT_FOUND, "commerce.unknown"),
        E::CouponInvalid => (StatusCode::UNPROCESSABLE_ENTITY, "commerce.coupon.invalid"),
        E::Insufficient { .. } => (StatusCode::CONFLICT, "commerce.stock"),
        E::Duplicate(_) => (StatusCode::CONFLICT, "commerce.duplicate"),
        E::Illegal { .. } | E::PaymentGuard { .. } | E::Closed { .. } | E::Pay(_) => {
            (StatusCode::CONFLICT, "commerce.illegal")
        }
        E::Blocked(codes) => {
            let v = json!({ "error": "commerce.blocked", "codes": codes });
            return js(StatusCode::UNPROCESSABLE_ENTITY, &v);
        }
        E::NotSellable(_) | E::Unconfigured(_) | E::TooManyLines { .. } | E::Invalid(_) => {
            (StatusCode::UNPROCESSABLE_ENTITY, "commerce.invalid")
        }
        E::Store(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    error(code, err)
}

/// The commerce plugin with every route wired over the host's store and services.
#[derive(Clone)]
pub struct CommerceWeb {
    st: St,
}

impl CommerceWeb {
    /// `shop` supplies the store and clock; settings are read live through `host`.
    pub fn new(shop: Commerce, host: Arc<dyn Host>) -> Self {
        Self {
            st: St { shop, host },
        }
    }
}

impl fmt::Debug for CommerceWeb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommerceWeb").finish_non_exhaustive()
    }
}

impl Plugin for CommerceWeb {
    fn manifest(&self) -> &'static str {
        CommercePlugin.manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        CommercePlugin.migrations()
    }
    fn settings_schema(&self) -> Option<&'static str> {
        CommercePlugin.settings_schema()
    }
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        crate::web_staff::panels()
    }
    fn routes(&self) -> Option<Router> {
        let s = &self.st;
        let r = ping()
            .merge(crate::web_shop::router(s.clone()))
            .merge(crate::web_checkout::router(s.clone()))
            .merge(crate::web_mine::router(s.clone()))
            .merge(crate::web_admin::router(s.clone()))
            .merge(crate::web_orders::router(s.clone()))
            .merge(crate::web_staff::router(s.clone()));
        Some(r)
    }
}

/// `GET /ping`, mounted with or without the host wired.
pub(crate) fn ping() -> Router {
    Router::new().route("/ping", get(|| async { "commerce ok" }))
}
