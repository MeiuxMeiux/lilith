//! V2-07b secret-ref swap: granted refs reach the wire, everything else is refused and
//! audited before anything is sent, and no plaintext lands in errors, audit or fixtures.

use std::sync::Mutex;

use lilith_egress::Request;
use lilith_sdk::caps::{EgressPort, HttpRequest, HttpResponse, DENIED_ACTION};

use super::{Fx, NOTES, URL};
use crate::plugins::ports::{RefDenied, SecretEgress, Wire, WireFuture, SECRET_REF};

#[path = "ports_bearer.rs"]
mod bearer;

const FAKE: &str = "nocturne-fake-notes-token-4b2e";

/// In-memory wire: records what would have left, answers 200.
#[derive(Default)]
struct Mock(Mutex<Vec<Request>>);

impl Wire for Mock {
    fn wire(&self, req: Request) -> WireFuture<'_> {
        self.0.lock().unwrap().push(req);
        Box::pin(async {
            Ok(HttpResponse {
                status: 200,
                headers: vec![],
                body: b"ok".to_vec(),
            })
        })
    }
}

fn req(token_header: &str) -> HttpRequest {
    let mut r = HttpRequest::get("notes:fetch", URL);
    r.headers.push(("x-api-token".into(), token_header.into()));
    r.headers.push(("accept".into(), "application/json".into()));
    r
}

fn rows(fx: &Fx) -> Vec<(String, String, String, String)> {
    let sql = "SELECT actor, action, target, data FROM audit_log ORDER BY seq";
    fx.store.read(|c| c.all(sql, [])).unwrap()
}

fn scoped<'a>(fx: &'a Fx, wire: &'a Mock) -> SecretEgress<'a> {
    let m = fx.plugins.manifest("nocturne-notes").unwrap();
    SecretEgress::new(wire, Some(&fx.host.secrets.0), &fx.host.audit, m)
}

#[tokio::test]
async fn granted_ref_is_swapped_and_plain_values_pass_through() {
    let fx = Fx::new(NOTES);
    fx.host
        .secrets
        .0
        .put("notes_api_token", FAKE.as_bytes())
        .unwrap();
    let wire = Mock::default();
    let se = scoped(&fx, &wire);
    let resp = se.send(req(&format!("{SECRET_REF}notes_api_token"))).await;
    assert_eq!(resp.unwrap().status, 200);
    let seen = wire.0.lock().unwrap();
    let s = &seen[0].secrets()[0];
    assert_eq!(
        (s.header(), s.ref_name(), s.expose()),
        ("x-api-token", "notes_api_token", FAKE)
    );
    assert_eq!(
        seen[0].headers,
        [("accept".into(), "application/json".into())],
        "untouched"
    );
    assert!(!format!("{:?}", seen[0]).contains(FAKE), "Debug redacted");
    assert!(rows(&fx).is_empty());
}

#[tokio::test]
async fn ungranted_unknown_or_cleared_ref_is_refused_audited_unsent() {
    let fx = Fx::new(NOTES);
    let vault = &fx.host.secrets.0;
    vault.put("mail_api_token", FAKE.as_bytes()).unwrap();
    let wire = Mock::default();
    let se = scoped(&fx, &wire);
    let cases = [
        (
            "mail_api_token",
            RefDenied::Ungranted("mail_api_token".into()),
        ),
        (
            "notes_api_token",
            RefDenied::Unavailable("notes_api_token".into()),
        ),
    ];
    for (name, want) in cases {
        let got = se.resolve(req(&format!("{SECRET_REF}{name}"))).err();
        assert_eq!(got, Some(want));
    }
    vault.put("notes_api_token", FAKE.as_bytes()).unwrap();
    vault.clear("notes_api_token").unwrap();
    let err = se.send(req(&format!("{SECRET_REF}notes_api_token"))).await;
    let err = err.unwrap_err();
    assert!(err.starts_with("denied: "), "{err}");
    assert!(wire.0.lock().unwrap().is_empty(), "nothing left");
    let r = rows(&fx);
    let targets: Vec<&str> = r.iter().map(|x| x.2.as_str()).collect();
    let want = ["secret-ref:mail_api_token", "secret-ref:notes_api_token"];
    assert_eq!(targets, [want[0], want[1], want[1]]);
    assert!(r
        .iter()
        .all(|x| x.0 == "plugin:nocturne-notes" && x.1 == DENIED_ACTION));
}

#[tokio::test]
async fn no_plaintext_in_fixtures_errors_debug_or_audit() {
    let fx = Fx::new(NOTES);
    fx.host
        .secrets
        .0
        .put("notes_api_token", FAKE.as_bytes())
        .unwrap();
    let scope = fx.plugins.scoped("nocturne-notes", &fx.host).unwrap();
    let ctx = scope.ctx();
    let good = req(&format!("{SECRET_REF}notes_api_token"));
    let mut log = format!("{good:?}\n{ctx:?}\n");
    let resp = ctx.http(good).await.unwrap();
    assert_eq!((resp.status, resp.body.as_slice()), (200, &b"pong"[..]));
    log += &format!("{resp:?}\n");
    let bad = req(&format!("{SECRET_REF}mail_api_token"));
    log += &format!("{:?}\n", ctx.http(bad).await);
    let mut nested = HttpRequest::get("notes:fetch", "https://api.notes.example/v1/none");
    nested.headers = req(&format!("{SECRET_REF}notes_api_token")).headers;
    let miss = ctx.http(nested).await.unwrap_err();
    log += &format!("{miss}\n{miss:?}\n{:?}\n", rows(&fx));
    for e in std::fs::read_dir(fx.dir.path().join("fixtures")).unwrap() {
        log += &String::from_utf8_lossy(&std::fs::read(e.unwrap().path()).unwrap());
    }
    assert!(log.contains("secret-ref:mail_api_token"), "{log}");
    assert!(
        !log.contains(FAKE) && !log.contains("4b2e"),
        "plaintext leaked: {log}"
    );
}
