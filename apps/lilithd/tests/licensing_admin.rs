#![cfg(feature = "licensing")]
//! L1-04 the licensing admin API through the real host: kernel gate (session, CSRF), live
//! RBAC per role, a fresh step-up on writes, the kernel audit chain, and the human key in
//! the issue answer only (not in a list, the audit log or any database file).

use crate::rig;

use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use rig::{parse, Rig, Who};

const KEYS: &str = "/p/licensing/admin/keys";
const PUBLIC: &str = "/p/licensing/admin/public-key";
const NEW: &str = r#"{"product":"Nocturne","plan":"studio","seats":2,"expires":4102444800,"label":"Spring order"}"#;

fn up() -> Rig {
    let r = rig::rig();
    r.booted.state.plugins.enable("licensing").unwrap();
    r
}

fn user(r: &Rig, owner: &Who, role: &str) -> Who {
    let id = rbac::in_tx(&r.booted.state.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, "Nocturne Ada", role)
    });
    r.who(id.unwrap())
}

/// Status and the `error` word.
async fn ask(r: &Rig, m: &str, url: &str, who: Option<&Who>, body: Option<&str>) -> (u16, String) {
    let (code, res, text) = r.call(m, url, who, true, body).await;
    if code == 200 {
        assert_eq!(res.headers()["cache-control"], "no-store", "{url}");
        return (code, text);
    }
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    (code, v["error"].as_str().unwrap_or_default().to_string())
}

#[tokio::test]
async fn role_matrix_refuses_before_the_body_is_read() {
    let r = up();
    let owner = r.owner();
    let revoke = format!("{KEYS}/none/revoke");
    // (role, may view, may write)
    for (role, view, write) in [
        ("member", false, false),
        ("editor", false, false),
        ("support", true, false),
        ("admin", true, true),
    ] {
        let w = r.step_up(&user(&r, &owner, role));
        for url in [KEYS, PUBLIC] {
            let (code, _) = ask(&r, "GET", url, Some(&w), None).await;
            assert_eq!(code, if view { 200 } else { 403 }, "{role} GET {url}");
        }
        for url in [KEYS, revoke.as_str()] {
            let (code, why) = ask(&r, "POST", url, Some(&w), Some("{not json")).await;
            let want = if write {
                (400, "body")
            } else {
                (403, "forbidden")
            };
            assert_eq!((code, why.as_str()), want, "{role} POST {url}");
        }
    }
    assert_eq!(ask(&r, "GET", KEYS, None, None).await.0, 401);
    assert_eq!(ask(&r, "POST", KEYS, None, Some(NEW)).await.0, 401);
}

#[tokio::test]
async fn owner_issues_lists_and_revokes_and_the_key_shows_once() {
    let r = up();
    let stale = r.owner();
    let (code, why) = ask(&r, "POST", KEYS, Some(&stale), Some(NEW)).await;
    assert_eq!((code, why.as_str()), (403, "step_up"));
    let owner = r.step_up(&stale);
    let (code, _, _) = r.call("POST", KEYS, Some(&owner), false, Some(NEW)).await;
    assert_eq!(code, 403, "no CSRF");
    let (code, text) = ask(&r, "POST", KEYS, Some(&owner), Some(NEW)).await;
    assert_eq!(code, 200, "{text}");
    let (key, id) = (parse(&text)["key"].clone(), parse(&text)["key_id"].clone());
    let (key, id) = (key.as_str().unwrap(), id.as_str().unwrap());
    assert_eq!(key.len(), 29, "five groups of five");
    let one = format!("{KEYS}/{id}");
    let (_, list) = ask(&r, "GET", KEYS, Some(&owner), None).await;
    let (_, detail) = ask(&r, "GET", &one, Some(&owner), None).await;
    let row = &parse(&list)["keys"][0];
    assert_eq!(
        (&row["label"], &row["seats_used"]),
        (&"Spring order".into(), &0.into())
    );
    assert_eq!(&parse(&detail)["key"], row);
    let (_, public) = ask(&r, "GET", PUBLIC, Some(&owner), None).await;
    let public = parse(&public)["public_key"].clone();
    assert!(public.as_str().unwrap().starts_with("ed25519:"));

    let stop = format!("{one}/revoke");
    let why = Some(r#"{"reason":"refunded"}"#);
    assert_eq!(ask(&r, "POST", &stop, Some(&owner), why).await.0, 200);
    let (code, word) = ask(&r, "POST", &stop, Some(&owner), why).await;
    assert_eq!((code, word.as_str()), (409, "revoked"));
    let (code, _) = ask(&r, "GET", &format!("{KEYS}/none"), Some(&owner), None).await;
    assert_eq!(code, 404);

    let q = "SELECT action, actor, target, data FROM audit_log \
             WHERE action LIKE 'licensing.%' ORDER BY seq";
    type Row = (String, String, String, String);
    let log: Vec<Row> = r.booted.state.store.read(|c| c.all(q, [])).unwrap();
    let acts: Vec<&str> = log.iter().map(|l| l.0.as_str()).collect();
    assert_eq!(acts, ["licensing.issue", "licensing.revoke"]);
    assert!(log
        .iter()
        .all(|l| l.1 == owner.user.to_string() && l.2 == id));

    let bare = key.replace('-', "");
    for hay in [&list, &detail, &format!("{log:?}")] {
        assert!(
            !hay.contains(key) && !hay.contains(&bare),
            "key leaked: {hay}"
        );
    }
    let mut scanned = 0;
    for f in std::fs::read_dir(r.dir.path().join("data/db")).unwrap() {
        let path = f.unwrap().path();
        if path.is_file() {
            let raw = std::fs::read(&path).unwrap();
            scanned += raw.len();
            for k in [key, &bare] {
                let hit = raw.windows(k.len()).any(|w| w == k.as_bytes());
                assert!(!hit, "key in {}", path.display());
            }
        }
    }
    assert!(scanned > 4096, "scanned real files");
}

#[tokio::test]
async fn disabled_is_404() {
    let r = up();
    let owner = r.step_up(&r.owner());
    r.booted.state.plugins.disable("licensing").unwrap();
    for (m, url) in [("GET", KEYS), ("POST", KEYS), ("GET", PUBLIC)] {
        assert_eq!(
            ask(&r, m, url, Some(&owner), Some(NEW)).await.0,
            404,
            "{m} {url}"
        );
    }
}
