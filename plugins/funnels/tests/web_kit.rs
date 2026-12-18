//! Web rig: the mounted router over the shared rig, with fake host ports. The bot check
//! passes a form carrying `_t=ok`; the session reads `x-who` and grants from a fixed list;
//! `x-step: 1` is a fresh step-up.
#![allow(dead_code)]

use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use axum::body::{to_bytes, Body};
use axum::http::{header, Request, Response};
use axum::Router;
use lilith_plugin_funnels::web::{router, Web};
use lilith_plugin_funnels::{BotCheck, Copy, MailList, Session, StepKind};
use tower::ServiceExt;

use crate::common::{rig, Rig};

pub struct Bot;
impl BotCheck for Bot {
    fn fields(&self) -> Vec<(String, String)> {
        vec![("_t".into(), "ok".into())]
    }
    fn human(&self, _: Option<IpAddr>, form: &[(String, String)]) -> bool {
        form.iter().any(|(k, v)| k == "_t" && v == "ok")
    }
}

#[derive(Default)]
pub struct Mail(pub Mutex<Vec<(String, String, String)>>);
impl MailList for Mail {
    fn subscribe(&self, list: &str, email: &str, consent: &str) -> Result<(), String> {
        let row = (list.into(), email.into(), consent.into());
        self.0.lock().unwrap().push(row);
        Ok(())
    }
}

pub struct Who;
impl Session for Who {
    fn who(&self, head: &axum::http::HeaderMap) -> Option<String> {
        head.get("x-who")?.to_str().ok().map(str::to_owned)
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        member == "admin" && perm.starts_with("funnels.")
    }
    /// `x-step: 1` = a fresh passkey step-up.
    fn stepped_up(&self, head: &axum::http::HeaderMap) -> bool {
        head.get("x-step").is_some_and(|v| v == "1")
    }
}

pub struct Site {
    pub rig: Rig,
    pub app: Router,
    pub mail: Arc<Mail>,
    /// (landing variant, capture variants A and B)
    pub vars: (String, String, String),
}

pub const ADMIN: &str = "nocturne-admin";

/// Funnel "launch": landing (one live variant), capture (A 75 / B 25), thank-you.
pub fn site() -> Site {
    let rig = rig();
    let (f, cap) = rig.launch();
    let steps = rig.book.steps(&f).unwrap();
    let land = rig.live(&steps[0].id, "Landing", 100);
    let a = rig.live(&cap, "A", 75);
    let b = rig.live(&cap, "B", 25);
    let ty = rig.book.add_step(ADMIN, &f, StepKind::ThankYou).unwrap();
    rig.live(&ty, "Thanks", 100);
    let words = |h: &str| Copy {
        headline: h.into(),
        text: "Nocturne <beta>".into(),
        ..Copy::default()
    };
    rig.book
        .set_copy(ADMIN, &land, &words("Meet Nocturne"))
        .unwrap();
    rig.book.set_copy(ADMIN, &a, &words("Join A")).unwrap();
    rig.book.set_copy(ADMIN, &b, &words("Join B")).unwrap();
    let mail = Arc::new(Mail::default());
    let web = Web {
        book: rig.book.clone(),
        bot: Arc::new(Bot),
        mail: mail.clone(),
        session: Arc::new(Who),
    };
    Site {
        rig,
        app: router(web),
        mail,
        vars: (land, a, b),
    }
}

pub async fn send(app: &Router, req: Request<Body>) -> (Response<Body>, String) {
    let res = app.clone().oneshot(req).await.unwrap();
    let (parts, body) = res.into_parts();
    let text = String::from_utf8_lossy(&to_bytes(body, 1 << 20).await.unwrap()).into_owned();
    (Response::from_parts(parts, Body::empty()), text)
}

pub fn get(path: &str, head: &[(&str, &str)]) -> Request<Body> {
    let mut r = Request::get(path);
    for (k, v) in head {
        r = r.header(*k, *v);
    }
    r.body(Body::empty()).unwrap()
}

pub fn post(path: &str, form: &str, head: &[(&str, &str)]) -> Request<Body> {
    let mut r =
        Request::post(path).header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    for (k, v) in head {
        r = r.header(*k, *v);
    }
    r.body(Body::from(form.to_owned())).unwrap()
}

pub fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}
