//! One denial per port through the kernel path: typed error plus one audit row.

use lilith_sdk::caps::{Denied, HttpRequest, DENIED_ACTION};

use super::{Fx, NOTES};
use crate::plugins::CtxError;

fn one_row(fx: &Fx, target: &str) {
    let rows = fx.audit_rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    let (actor, action, t) = &rows[0];
    assert_eq!(actor, "plugin:nocturne-notes");
    assert_eq!(action, DENIED_ACTION);
    assert_eq!(t, target);
}

#[test]
fn other_plugins_table_is_denied_and_audited() {
    let fx = Fx::new(NOTES);
    let ctx = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap();
    let sql = "SELECT id FROM nocturne_mail_items";
    let err = ctx.all::<(i64,)>(sql, &[]).unwrap_err();
    assert!(matches!(err.denied(), Some(Denied::Table(_))), "{err}");
    let t = fx.audit_rows()[0].2.clone();
    assert!(t.starts_with("table:"), "{t}");
    one_row(&fx, &t);
}

#[test]
fn undeclared_secret_is_denied_and_audited() {
    let fx = Fx::new(NOTES);
    let vault = &fx.host.secrets.0;
    vault.put("mail_api_token", b"nocturne-fake-0000").unwrap();
    let ctx = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap();
    let err = ctx.secret("mail_api_token").unwrap_err();
    let want = Denied::Secret("mail_api_token".into());
    assert_eq!(err.denied(), Some(&want));
    one_row(&fx, "secret:mail_api_token");
}

#[tokio::test]
async fn undeclared_host_is_denied_and_audited() {
    let fx = Fx::new(NOTES);
    let ctx = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap();
    let req = HttpRequest::get("notes:fetch", "https://api.mail.example/v1/send");
    let err = ctx.http(req).await.unwrap_err();
    assert!(matches!(err.denied(), Some(Denied::Host { .. })), "{err}");
    one_row(&fx, "host:api.mail.example");
}

#[test]
fn undeclared_bucket_is_denied_and_audited() {
    let fx = Fx::new(NOTES);
    let ctx = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap();
    let err = ctx.bucket("mail").err().unwrap();
    assert_eq!(err.denied(), Some(&Denied::Bucket("mail".into())));
    one_row(&fx, "bucket:mail");
}

#[test]
fn forbidden_capability_gets_no_ctx_and_is_audited() {
    let text = NOTES.replace("\"store:own\",", "\"store:own\", \"budget:raise\",");
    let fx = Fx::new(&text);
    let err = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap_err();
    let CtxError::Denied(e) = &err else {
        panic!("{err}")
    };
    assert_eq!(e.denied(), Some(&Denied::Forbidden("budget:raise".into())));
    one_row(&fx, "forbidden:budget:raise");
}
