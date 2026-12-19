//! W3-04b (Ariadne) route-perm parity: `lilithd::perms::ROUTES` lists exactly the routes
//! the code mounts (scanner, `route_perms_scan.rs`); on the live app each listed method
//! is served and every other method on a listed path is a 405.
//! Every `perm:` is a registered, active core permission; a sample of routes refuses a
//! role without the perm (403) and admits one with it; public routes need no session.

use crate::rig;
#[path = "route_perms_scan.rs"]
mod scan;

use std::collections::BTreeSet;

use axum::body::Body;
use axum::http::Request;
use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use lilithd::perms::{table, Need};

fn sample(path: &str) -> String {
    let seg = |s: &str| match s.starts_with('{') {
        true => "nocturne".to_string(),
        false => s.to_string(),
    };
    path.split('/').map(seg).collect::<Vec<_>>().join("/")
}

async fn answer(r: &rig::Rig, method: &str, path: &str) -> (u16, String) {
    let req = Request::builder().method(method).uri(sample(path));
    let (code, _, body) = r.send(req.body(Body::empty()).unwrap()).await;
    (code, body)
}

#[test]
fn table_matches_the_mounted_routes() {
    let listed: BTreeSet<_> = table().into_iter().map(|(m, p, _)| (m, p)).collect();
    assert_eq!(listed.len(), table().len(), "duplicate route lines");
    let mounted = scan::scan();
    #[cfg(not(feature = "passphrase"))]
    let mounted = super::passkey_only::unmounted_without_the_feature(mounted);
    assert!(mounted.len() > 50, "scanner found too little: {mounted:?}");
    let unlisted: Vec<_> = mounted.difference(&listed).collect();
    let stale: Vec<_> = listed.difference(&mounted).collect();
    let ok = unlisted.is_empty() && stale.is_empty();
    assert!(ok, "unlisted {unlisted:?}, stale (no route) {stale:?}");
}

#[test]
fn scanner_reads_formats_consts_and_top_level_methods() {
    let src = "const P: &str = \"/x/p\";\nfn r() {\nlet d = \"/x/d\";\n\
               Router::new().route(&format!(\"{d}/{{id}}\"), put(a).delete(b))\n\
               // .route(\"/gone\", get(c))\n\
               .route(P, get(|s| s.get(1)).layer(Lim::max(9)))\n\
               .route_layer(x); }";
    let got: Vec<String> = scan::scan_src(src)
        .into_iter()
        .map(|(m, p)| format!("{m} {p}"))
        .collect();
    assert_eq!(got, ["DELETE /x/d/{id}", "GET /x/p", "PUT /x/d/{id}"]);
}

/// A 405 proves a router matched the path (the fallback never answers 405), so each
/// listed path must give 405 for every unlisted method and something else for listed ones.
#[tokio::test]
async fn every_listed_route_is_live_and_other_methods_are_405() {
    let mut r = rig::with_book(rig::BOOK); // a book mounts /build
    let rows = table();
    let paths: BTreeSet<&String> = rows.iter().map(|(_, p, _)| p).collect();
    // A gate that hides its paths (`(else 404)` rows, HEARTH-02) answers 404 to every method.
    let hidden = |p: &str| {
        rows.iter()
            .any(|(_, rp, n)| rp == p && format!("{n:?}").contains("(else 404)"))
    };
    for p in paths {
        for m in ["GET", "POST", "PUT", "DELETE", "PATCH"] {
            let listed = rows.iter().any(|(rm, rp, _)| rm == m && rp == p);
            let mut code = answer(&r, m, p).await.0;
            if code == 429 {
                r = rig::with_book(rig::BOOK); // rate-limited auth paths: retry on a fresh app
                code = answer(&r, m, p).await.0;
            }
            match listed {
                true => assert_ne!(code, 405, "{m} {p} is listed but not served"),
                false if hidden(p) => assert_eq!(code, 404, "{m} {p} must stay hidden"),
                false => assert_eq!(code, 405, "{m} {p} is served but unlisted"),
            }
        }
    }
}

#[test]
fn every_listed_perm_is_a_registered_core_perm() {
    let r = rig::rig();
    let q = "SELECT EXISTS (SELECT 1 FROM rbac_permissions
             WHERE id = ?1 AND owner = 'core' AND active = 1)";
    let store = &r.booted.state.store;
    for (m, p, need) in table() {
        if let Need::Perm(id) = need {
            let ok = store.read(|c| Ok(c.one::<(bool,)>(q, [&id])?.0)).unwrap();
            assert!(ok, "{m} {p}: {id} is not a registered core permission");
        }
    }
}

#[tokio::test]
async fn sample_routes_refuse_without_the_perm_and_admit_with_it() {
    let r = rig::rig();
    let owner = r.owner();
    let mk = |role: &str| {
        let st = &r.booted.state;
        let id = rbac::in_tx(&st.store, |c| {
            rbac::create_user(c, &ChainHook, owner.user, &format!("Nocturne {role}"), role)
        });
        r.who(id.unwrap())
    };
    let (admin, editor, member) = (mk("admin"), mk("editor"), mk("member"));
    let (moderator, support) = (mk("moderator"), mk("support"));
    let phrase = ("/admin/api/settings/passphrase", &admin, &owner);
    let cases = [
        ("/admin/api/users", &member, &support),
        ("/admin/api/held", &editor, &moderator),
        ("/admin/api/costs", &editor, &admin),
        ("/admin/api/plugins", &moderator, &admin),
    ];
    let cases = cases
        .into_iter()
        .chain(cfg!(feature = "passphrase").then_some(phrase));
    for (url, lacks, holds) in cases {
        let (code, _, _) = r.call("GET", url, Some(lacks), false, None).await;
        assert_eq!(code, 403, "{url}: a role without the perm");
        let (code, _, body) = r.call("GET", url, Some(holds), false, None).await;
        assert_eq!(code, 200, "{url}: a role with the perm: {body}");
    }
}

#[tokio::test]
async fn public_routes_need_no_session() {
    let r = rig::rig();
    for (m, p, need) in table() {
        if matches!(need, Need::Public(_)) {
            let (code, _) = answer(&r, &m, &p).await;
            assert!(code != 401 && code != 403, "{m} {p} refused: {code}");
        }
    }
    for url in ["/health", "/healthz", "/version", "/admin/setup"] {
        assert_eq!(answer(&r, "GET", url).await.0, 200, "{url}");
    }
}
