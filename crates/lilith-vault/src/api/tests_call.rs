//! Rig helpers: sign in (with or without step-up), send one request, read the audit log.

use axum::body::{to_bytes, Body};
use axum::http::Request as HttpReq;
use lilith_auth::session::{Issued, COOKIE, CSRF_HEADER};
use lilith_auth::webauthn::SignIn;
use lilith_store::Ulid;
use tower::ServiceExt;

use super::tests_rig::Rig;

pub(super) struct Out {
    pub status: u16,
    pub head: String,
    pub body: String,
}

impl Rig {
    /// A signed-in session for `user`; `step_up` adds a fresh passkey assertion.
    pub fn login(&self, user: Ulid, step_up: bool) -> Issued {
        let who = || SignIn {
            user,
            passkey: Ulid::new(),
        };
        let i = self
            .sessions
            .sign_in(&self.store, who(), "Nocturne laptop", None)
            .unwrap();
        if !step_up {
            return i;
        }
        self.sessions.step_up(&self.store, &i.token, who()).unwrap()
    }

    /// Send one request; `csrf` adds the session's CSRF header, `bearer` a token.
    pub async fn call(
        &self,
        m: &str,
        uri: &str,
        who: Option<&Issued>,
        csrf: bool,
        body: &str,
    ) -> Out {
        self.send(m, uri, who, csrf, None, body).await
    }

    pub async fn send(
        &self,
        m: &str,
        uri: &str,
        who: Option<&Issued>,
        csrf: bool,
        bearer: Option<&str>,
        body: &str,
    ) -> Out {
        let mut b = HttpReq::builder().method(m).uri(uri);
        if let Some(t) = bearer {
            b = b.header("authorization", format!("Bearer {t}"));
        }
        if let Some(i) = who {
            b = b.header("cookie", format!("{COOKIE}={}", i.token));
            if csrf {
                b = b.header(CSRF_HEADER, &i.csrf);
            }
        }
        let res = self
            .app
            .clone()
            .oneshot(b.body(Body::from(body.to_owned())).unwrap());
        let res = res.await.unwrap();
        let head = format!("{:?}", res.headers());
        let status = res.status().as_u16();
        let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
        Out {
            status,
            head,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    /// Every audit row's actor, action, target and data, one line each.
    pub fn audit_rows(&self) -> Vec<String> {
        let q = "SELECT actor || ' ' || action || ' ' || target || ' ' || data FROM audit_log ORDER BY seq";
        self.store
            .read(|c| c.all::<(String,)>(q, []))
            .unwrap()
            .into_iter()
            .map(|r| r.0)
            .collect()
    }
}
