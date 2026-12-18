//! The fake host: bot verdict, caller and throttle are fixed per test; parts travel
//! as JSON `[[name, [bytes]]]` under content type `test/parts`.

use axum::body::Bytes;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Extensions, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_plugin_tickets::web::View;
use lilith_plugin_tickets::{Caller, Host};

#[derive(Default, Clone)]
pub struct Fake {
    pub bot: bool,
    pub who: Option<Caller>,
    pub slow: Option<u64>,
    /// Render pages (as the `View` in Debug form) instead of declining.
    pub page: bool,
}

impl Fake {
    pub fn bot_ok() -> Self {
        Self {
            bot: true,
            ..Self::default()
        }
    }
    pub fn member(csrf_ok: bool) -> Self {
        let who = Some(Caller {
            id: "m1".into(),
            csrf_ok,
        });
        Self {
            who,
            ..Self::default()
        }
    }
    pub fn slow() -> Self {
        Self {
            slow: Some(7),
            bot: true,
            ..Self::default()
        }
    }
}

impl Host for Fake {
    fn who(&self, _: &HeaderMap) -> Option<Caller> {
        self.who.clone()
    }
    fn throttle(&self, _: &Request) -> Result<(), u64> {
        self.slow.map_or(Ok(()), Err)
    }
    fn bot(&self, _: &Parts, fields: &[(String, String)]) -> bool {
        self.bot && fields.iter().all(|(k, _)| k != "smuggled")
    }
    fn form(&self) -> Vec<(String, String)> {
        let f = [("_t", "t0"), ("_n", "n0"), ("website", "")];
        f.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }
    fn csrf(&self, _: &HeaderMap) -> Option<String> {
        self.who.as_ref().map(|c| format!("tok-{}", c.id))
    }
    fn page(&self, _: &HeaderMap, _: &Extensions, code: StatusCode, v: &View) -> Option<Response> {
        self.page.then(|| (code, format!("{v:?}")).into_response())
    }
    fn parts(&self, ct: &str, body: &Bytes) -> Option<Vec<(String, Bytes)>> {
        let list: Vec<(String, Vec<u8>)> =
            (ct == "test/parts").then(|| serde_json::from_slice(body).ok())??;
        Some(list.into_iter().map(|(n, v)| (n, Bytes::from(v))).collect())
    }
}
