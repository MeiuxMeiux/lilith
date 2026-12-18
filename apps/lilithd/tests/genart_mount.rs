//! G9-MOUNT (`--features genart`): disabled = 404, no genart table; enabled, the local PNG
//! wears the admin default skin's palette (else `Palette::default()`), $0, no ledger row;
//! a paid kind with no `<product>.art` cap = 402 + raise hint, no cap. Session, perm, CSRF.
#![cfg(feature = "genart")]

use crate::rig;

use genart::local::{background::background, Background::Gradient, Palette};
use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use serde_json::Value;

use rig::{Rig, Who};

const LOCAL: &str = "/admin/api/genart/local";
const GENERATE: &str = "/admin/api/genart/generate";
const BG: &str = r#"{"kind":"gradient","width":64,"height":40}"#;

fn count(r: &Rig, q: &str) -> i64 {
    let store = &r.booted.state.store;
    store.read(|c| Ok(c.one::<(i64,)>(q, ())?.0)).unwrap()
}

fn genart_rows(r: &Rig) -> i64 {
    count(
        r,
        "SELECT COUNT(*) FROM ledger_entries WHERE plugin = 'genart'",
    )
}

fn caps(r: &Rig) -> i64 {
    count(r, "SELECT COUNT(*) FROM ledger_caps")
}

fn user(r: &Rig, owner: &Who, role: &str) -> Who {
    let st = &r.booted.state;
    let id = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, "Nocturne member", role)
    });
    r.who(id.unwrap())
}

#[tokio::test]
async fn disabled_is_404_and_touches_no_table() {
    let r = rig::rig();
    let owner = r.owner();
    assert!(r.booted.state.plugins.ids().iter().any(|id| id == "genart"));
    for url in [LOCAL, GENERATE] {
        let (code, _, body) = r.call("POST", url, Some(&owner), true, Some(BG)).await;
        assert_eq!(code, 404, "{url}: {body}");
        assert!(body.contains("genart_off"), "{body}");
    }
    let q = "SELECT COUNT(*) FROM sqlite_master WHERE name LIKE 'genart\\_%' ESCAPE '\\'";
    assert_eq!(count(&r, q), 0, "a disabled plugin created tables");
    assert_eq!(genart_rows(&r), 0);
}

#[tokio::test]
async fn local_op_is_a_png_at_zero_with_no_ledger_row() {
    let r = rig::rig();
    r.booted.state.plugins.enable("genart").unwrap();
    let owner = r.owner();
    let (code, res, body) = r.call("POST", LOCAL, Some(&owner), true, Some(BG)).await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(res.headers()["content-type"], "image/png");
    assert!(body.starts_with("\u{fffd}PNG") && body.contains("IHDR"));
    assert_eq!(
        genart_rows(&r),
        0,
        "the local path never reaches the ledger"
    );
    assert_eq!(caps(&r), 0);
    let bad = r#"{"kind":"noise","width":4097,"height":1}"#;
    let (code, _, _) = r.call("POST", LOCAL, Some(&owner), true, Some(bad)).await;
    assert_eq!(code, 422);
}

fn skin(r: &Rig, default: Option<&str>) {
    let Some(default) = default else { return };
    let json = format!(r#"{{"default":{default},"mode_default":"auto","user_choice":"on"}}"#);
    let q = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
             SELECT 'lilith.skin', COALESCE(MAX(rev), 0) + 1, ?1, 0, 'nocturne-test'
             FROM plugin_settings_revs WHERE plugin = 'lilith.skin'";
    let store = &r.booted.state.store;
    store.write(|c| c.execute(q, [json]).map(|_| ())).unwrap();
}

#[tokio::test]
async fn local_op_wears_the_active_skin_palette() {
    let r = rig::rig();
    r.booted.state.plugins.enable("genart").unwrap();
    let owner = r.owner();
    let fonts = lilithd::skin::fonts().unwrap();
    let of = |id: &str| Palette::from_tokens(&lilithd::skin::by_id(id, &fonts).unwrap().tokens);
    let mut seen = Vec::new();
    for (default, want) in [
        (None, of(lilithd::skin::DEFAULT_ID)),
        (Some(r#"{"pack":"paper"}"#), of("paper")),
        (Some(r#"{"pack":"velvet"}"#), of("velvet")),
        (Some(r#"{"seeds":["nope","nope"]}"#), Palette::default()),
    ] {
        skin(&r, default);
        let (code, _, body) = r.call("POST", LOCAL, Some(&owner), true, Some(BG)).await;
        let png = background(Gradient, 64, 40, &want).unwrap();
        let want = String::from_utf8_lossy(&png);
        assert_eq!((code, &*body), (200, &*want), "{default:?}");
        assert!(!seen.contains(&body), "{default:?} drew another skin's PNG");
        seen.push(body);
    }
    assert_eq!(genart_rows(&r) + caps(&r), 0, "still $0, nothing held");
}

#[tokio::test]
async fn paid_kind_without_cap_is_refused_with_the_hint() {
    let r = rig::rig();
    r.booted.state.plugins.enable("genart").unwrap();
    let owner = r.owner();
    for kind in ["image", "text"] {
        let req = format!(r#"{{"kind":"{kind}","prompt":"Nocturne moon"}}"#);
        let (code, _, body) = r
            .call("POST", GENERATE, Some(&owner), true, Some(&req))
            .await;
        assert_eq!(code, 402, "{body}");
        let v: Value = rig::parse(&body);
        assert_eq!(v["error"], "capped");
        assert_eq!(v["sent"], false);
        let hint = v["hint"].as_str().unwrap();
        assert!(hint.contains("capped at $0"), "{hint}");
        assert!(
            hint.contains("Admin > Budgets") && hint.contains(".art"),
            "{hint}"
        );
    }
    assert_eq!(genart_rows(&r), 0, "nothing held");
    assert_eq!(caps(&r), 0, "no cap created");
}

#[tokio::test]
async fn live_perm_then_csrf() {
    let r = rig::rig();
    r.booted.state.plugins.enable("genart").unwrap();
    let owner = r.owner();
    let member = user(&r, &owner, "member");
    let (code, _, _) = r.call("POST", LOCAL, Some(&member), true, Some(BG)).await;
    assert_eq!(code, 403, "member lacks genart.use");
    let (code, _, _) = r.call("POST", LOCAL, Some(&owner), false, Some(BG)).await;
    assert_eq!(code, 403, "no CSRF token");
    let (code, _, _) = r.call("POST", LOCAL, None, false, Some(BG)).await;
    assert_eq!(code, 401, "no session");
}
