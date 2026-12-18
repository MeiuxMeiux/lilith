//! Declared access through the kernel path works; disabled or unknown plugins get no Ctx.

use lilith_sdk::caps::HttpRequest;

use super::{Fx, NOTES, URL};
use crate::plugins::{CtxError, Error};

#[tokio::test]
async fn enabled_plugin_gets_a_ctx_over_the_kernel_adapters() {
    let fx = Fx::new(NOTES);
    let vault = &fx.host.secrets.0;
    vault.put("notes_api_token", b"nocturne-fake-1234").unwrap();
    let ctx = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap();
    assert_eq!(ctx.plugin(), "nocturne-notes");
    let ins = "INSERT INTO nocturne_notes_items (body) VALUES (?1)";
    assert_eq!(ctx.execute(ins, &[&"first light"]).unwrap(), 1);
    let rows: Vec<(String,)> = ctx
        .all("SELECT body FROM nocturne_notes_items", &[])
        .unwrap();
    assert_eq!(rows, vec![("first light".to_string(),)]);
    let h = ctx.secret("notes_api_token").unwrap();
    assert!(!format!("{h:?}").contains("1234"), "handle is opaque");
    let resp = ctx
        .http(HttpRequest::get("notes:fetch", URL))
        .await
        .unwrap();
    assert_eq!((resp.status, resp.body.as_slice()), (200, &b"pong"[..]));
    let b = ctx.bucket("notes").unwrap();
    b.put("drafts/one.txt", b"hello").unwrap();
    assert_eq!(b.head("drafts/one.txt").unwrap(), Some(5));
    assert!(fx.dir.path().join("notes/drafts/one.txt").is_file());
    assert!(fx.audit_rows().is_empty());
}

#[test]
fn disabled_or_unknown_plugin_gets_no_ctx() {
    let fx = Fx::new(NOTES);
    let err = fx.plugins.ctx("nocturne-mail", &fx.host).unwrap_err();
    assert!(
        matches!(&err, CtxError::Disabled(id) if id == "nocturne-mail"),
        "{err}"
    );
    fx.plugins.disable("nocturne-notes").unwrap();
    let err = fx.plugins.ctx("nocturne-notes", &fx.host).unwrap_err();
    assert!(matches!(err, CtxError::Disabled(_)), "disabled means inert");
    let err = fx.plugins.ctx("nocturne-ghost", &fx.host).unwrap_err();
    assert!(matches!(err, CtxError::Plugin(Error::Unknown(_))), "{err}");
}
