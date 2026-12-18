//! M8-04a: a dump of every row of every mail table holds no plaintext subscriber email
//! (nor its hex), after subscribe, confirm, unsubscribe, export and the public routes.

use crate::common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::{block_on, Fx, MemSealer, NOW};
use lilith_sdk::Plugin;
use mail::lists::{self, Lists, Source, Subscribed};
use tower::ServiceExt;

const EMAILS: [&str; 2] = ["reader@nocturne.example", "night.owl@nocturne.example"];
const IP: &str = "203.0.113.7";

/// `quote()` of every column of every row of every `mail_%` table.
fn dump(fx: &Fx) -> String {
    let q = "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'mail_%'";
    let tables: Vec<(String,)> = fx.store.read(|c| c.all(q, [])).unwrap();
    assert!(tables.len() >= 7, "{tables:?}");
    let mut out = String::new();
    for (t,) in tables {
        let cq = "SELECT name FROM pragma_table_info(?1)";
        let cols: Vec<(String,)> = fx.store.read(|c| c.all(cq, [&t])).unwrap();
        let expr: Vec<String> = cols.iter().map(|(c,)| format!("quote(\"{c}\")")).collect();
        let sql = format!("SELECT {} FROM \"{t}\"", expr.join(" || '|' || "));
        let rows: Vec<(String,)> = fx.store.read(|c| c.all(&sql, [])).unwrap();
        out += &format!("{t}: {rows:?}\n");
    }
    out
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02X}")).collect()
}

fn call(app: &axum::Router, method: Method, path: &str) -> StatusCode {
    let req = Request::builder().method(method).uri(path);
    let req = req.body(Body::from("List-Unsubscribe=One-Click")).unwrap();
    block_on(app.clone().oneshot(req)).unwrap().status()
}

#[test]
fn db_dump_holds_no_plaintext_email() {
    // Leaked so the route runner can borrow them for 'static (tests only).
    let s: &'static MemSealer = Box::leak(Box::new(MemSealer::new()));
    let fx: &'static Fx = Box::leak(Box::new(Fx::new()));
    let l = Lists::new(s);
    l.ensure_list(&fx.ctx(), "news", "Nocturne news", NOW)
        .unwrap();
    let mut tokens = Vec::new();
    for e in EMAILS {
        let r = l.subscribe(&fx.ctx(), "news", e, (Source::Form, Some(IP)), NOW);
        let Subscribed::Pending { token, .. } = r.unwrap() else {
            panic!("pending")
        };
        tokens.push(token);
    }
    let (sub, list) = l.confirm(&fx.ctx(), &tokens[0], Some(IP), NOW).unwrap();
    l.export(&fx.ctx(), &l.export_token(sub), Some(IP), NOW)
        .unwrap();

    // Public routes, no session: confirm the second, one-click unsubscribe the first twice.
    let app = mail::Mail::default()
        .with_lists(move |c| lists::handle(&Lists::new(s), &fx.ctx(), &c, NOW + 1))
        .routes()
        .unwrap();
    let ok = call(&app, Method::POST, &format!("/lists/confirm/{}", tokens[1]));
    assert_eq!(ok, StatusCode::OK);
    let again = call(&app, Method::POST, &format!("/lists/confirm/{}", tokens[1]));
    assert_eq!(again, StatusCode::OK, "repeat confirm is idempotent");
    let path = format!("/lists/unsubscribe/{}", l.unsubscribe_token(sub, list));
    assert_eq!(
        call(&app, Method::GET, &path),
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(call(&app, Method::POST, &path), StatusCode::OK);
    assert_eq!(
        call(&app, Method::POST, &path),
        StatusCode::OK,
        "idempotent"
    );
    let unwired = mail::Mail::default().routes().unwrap();
    assert_eq!(call(&unwired, Method::POST, &path), StatusCode::NOT_FOUND);

    let db = dump(fx);
    assert!(
        db.contains("unsubscribe") && db.contains("X'"),
        "dump saw the rows"
    );
    for e in EMAILS {
        for needle in [
            e.to_string(),
            e.to_uppercase(),
            hex(e),
            "nocturne.example".into(),
        ] {
            assert!(
                !db.contains(&needle),
                "plaintext email in DB dump: {needle}"
            );
        }
    }
    assert!(!db.contains(IP), "raw ip stored");
    let n = |q: &str| -> i64 { fx.store.read(|c| c.all::<(i64,)>(q, [])).unwrap()[0].0 };
    assert_eq!(
        n("SELECT count(*) FROM mail_subscriptions WHERE status = 'confirmed'"),
        1
    );
    assert_eq!(
        n("SELECT count(*) FROM mail_consent WHERE action = 'unsubscribe'"),
        1
    );
}
