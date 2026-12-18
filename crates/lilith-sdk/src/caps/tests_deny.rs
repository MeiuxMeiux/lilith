//! Each undeclared reach gets a typed denial and exactly one audit row.

use crate::caps::tests::{Audit, Fx, MANIFEST};
use crate::caps::{CapError, Denied, Grants, HttpRequest, DENIED_ACTION};
use crate::Manifest;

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
    let fx = Fx::new();
    let audit = Audit(fx.store.clone());
    let ctx = fx.ctx(&audit);
    let sql = "SELECT id, body FROM nocturne_mail_outbox";
    let err = ctx.all::<(i64, String)>(sql, &[]).unwrap_err();
    assert!(matches!(err.denied(), Some(Denied::Table(_))), "{err}");
    let rows = fx.audit_rows();
    assert!(rows[0].2.starts_with("table:"), "{rows:?}");
    one_row(&fx, &rows[0].2);
    // Joins, subqueries, schema-qualified names and schema changes are refused too.
    for sql in [
        "SELECT i.id FROM nocturne_notes_items i JOIN nocturne_mail_outbox o ON o.id = i.id",
        "INSERT INTO nocturne_notes_items (body) SELECT body FROM nocturne_mail_outbox",
        "SELECT id FROM main.nocturne_notes_items",
        "SELECT seq FROM audit_log",
        "CREATE TABLE nocturne_notes_extra (id INTEGER)",
    ] {
        assert!(
            ctx.execute(sql, &[]).unwrap_err().denied().is_some(),
            "{sql}"
        );
    }
    assert_eq!(fx.audit_rows().len(), 6);
}

#[test]
fn undeclared_secret_is_denied_and_audited() {
    let fx = Fx::new();
    fx.vault
        .put("mail_server_token", b"nocturne-fake-0000")
        .unwrap();
    let audit = Audit(fx.store.clone());
    let err = fx.ctx(&audit).secret("mail_server_token").unwrap_err();
    assert_eq!(
        err.denied(),
        Some(&Denied::Secret("mail_server_token".into()))
    );
    one_row(&fx, "secret:mail_server_token");
}

#[tokio::test]
async fn undeclared_host_is_denied_and_audited() {
    let fx = Fx::new();
    let audit = Audit(fx.store.clone());
    let ctx = fx.ctx(&audit);
    let req = HttpRequest::get("notes:fetch", "https://api.mail.example/v1/send");
    let err = ctx.http(req).await.unwrap_err();
    let want = Denied::Host {
        capability: "notes:fetch".into(),
        host: "api.mail.example".into(),
    };
    assert_eq!(err.denied(), Some(&want));
    one_row(&fx, "host:api.mail.example");
    // Borrowing another plugin's egress capability is refused before egress sees it.
    let req = HttpRequest::get("mail:send", "https://api.mail.example/v1/send");
    let err = ctx.http(req).await.unwrap_err();
    assert_eq!(err.denied(), Some(&Denied::Capability("mail:send".into())));
}

#[test]
fn undeclared_bucket_is_denied_and_audited() {
    let fx = Fx::new();
    let audit = Audit(fx.store.clone());
    let err = fx.ctx(&audit).bucket("mail").err().unwrap();
    assert_eq!(err.denied(), Some(&Denied::Bucket("mail".into())));
    one_row(&fx, "bucket:mail");
}

#[test]
fn secret_passkey_and_budget_capabilities_are_never_granted() {
    for cap in [
        "vault:read",
        "secrets:read",
        "passkeys:manage",
        "auth:passkeys",
        "budget:raise",
    ] {
        let text = MANIFEST.replace("\"store:own\",", &format!("\"store:own\", \"{cap}\","));
        let (m, _) = Manifest::parse(&text).unwrap();
        assert_eq!(
            Grants::from_manifest(&m),
            Err(Denied::Forbidden(cap.into()))
        );
    }
}

#[test]
fn denial_is_still_refused_when_audit_fails() {
    struct Broken;
    impl crate::caps::AuditSink for Broken {
        fn append(&self, _: &str, _: &str, _: &str, _: &str) -> Result<(), String> {
            Err("audit store down".into())
        }
    }
    let fx = Fx::new();
    let (m, _) = Manifest::parse(MANIFEST).unwrap();
    let ports = crate::caps::Ports {
        audit: &Broken,
        secrets: &fx.vault,
        egress: &fx.egress,
        buckets: &fx.buckets,
    };
    let ctx = crate::caps::Ctx::new(Grants::from_manifest(&m).unwrap(), &fx.store, ports);
    let err = ctx.bucket("mail").err().unwrap();
    assert!(matches!(err, CapError::Unaudited { .. }), "{err}");
}
