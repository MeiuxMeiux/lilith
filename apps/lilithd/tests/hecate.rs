//! W3-02b2: ways-in, passphrase set/remove and the owner's switch over HTTP: CSRF and
//! step-up on writes, the last way in kept (409), switch off refuses without deleting.
#![cfg(feature = "passphrase")]

use crate::rig;

use lilith_store::Ulid;
use rig::{parse, rig, Rig, Who};

const WAYS: &str = "/admin/api/account/ways-in";
const PHRASE: &str = "/admin/api/account/passphrase";
const SWITCH: &str = "/admin/api/settings/passphrase";
const GOOD: &str = r#"{"passphrase":"velvet ash and gilt"}"#;

fn add_passkey(r: &Rig, user: Ulid) {
    let pk = Ulid::new();
    let sql = "INSERT INTO passkeys (id, user_id, label, credential_id, credential) VALUES (?1, ?2, 'k', ?3, '{}')";
    let st = &r.booted.state;
    st.store
        .write(|c| c.execute(sql, (pk, user, pk.to_string().into_bytes())))
        .unwrap();
}

async fn ways(r: &Rig, w: &Who) -> serde_json::Value {
    let (code, _, body) = r.call("GET", WAYS, Some(w), false, None).await;
    assert_eq!(code, 200, "{body}");
    parse(&body)
}

fn live_rows(r: &Rig) -> i64 {
    let sql = "SELECT count(*) FROM passphrases WHERE removed_ms IS NULL";
    let st = &r.booted.state;
    st.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
}

#[tokio::test]
async fn ways_in_set_and_remove() {
    let r = rig();
    let o = r.owner();
    let v = ways(&r, &o).await;
    assert_eq!(
        (v["count"].as_u64(), v["health"].as_u64()),
        (Some(0), Some(0))
    );
    assert_eq!(v["policy"]["available"], true);
    assert_eq!(
        (v["policy"]["on"].clone(), v["policy"]["min_len"].as_u64()),
        (true.into(), Some(12))
    );

    let (code, _, _) = r.call("PUT", PHRASE, Some(&o), false, Some(GOOD)).await;
    assert_eq!(code, 403, "CSRF on writes");
    let (code, res, _) = r.call("PUT", PHRASE, Some(&o), true, Some(GOOD)).await;
    assert_eq!(code, 401);
    assert!(
        res.headers().get("www-authenticate").is_some(),
        "step-up hint"
    );
    let up = r.step_up(&o);
    let short = r#"{"passphrase":"short"}"#;
    let (code, _, body) = r.call("PUT", PHRASE, Some(&up), true, Some(short)).await;
    assert_eq!((code, parse(&body)["min"].as_u64()), (400, Some(12)));
    let (code, _, body) = r.call("PUT", PHRASE, Some(&up), true, Some(GOOD)).await;
    assert_eq!(code, 200, "{body}");
    assert!(!body.contains("velvet"));
    let v = ways(&r, &up).await;
    assert_eq!(
        (v["passphrase"].clone(), v["count"].as_u64()),
        (true.into(), Some(1))
    );

    let (code, _, body) = r.call("DELETE", PHRASE, Some(&up), true, None).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (409, Some("last_way_in"))
    );
    assert_eq!(live_rows(&r), 1, "refused removal keeps the passphrase");
    add_passkey(&r, o.user);
    let (code, _, _) = r.call("DELETE", PHRASE, Some(&up), true, None).await;
    assert_eq!(code, 200);
    let v = ways(&r, &up).await;
    assert_eq!(
        (v["passphrase"].clone(), v["health"].as_u64()),
        (false.into(), Some(40))
    );
    let sql = "SELECT count(*) FROM audit_log WHERE action LIKE 'auth.passphrase_%'";
    let st = &r.booted.state;
    let n = st.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0;
    assert_eq!(n, 2, "set and remove are audited");
}

#[tokio::test]
async fn owner_switch_is_live_and_deletes_nothing() {
    let r = rig();
    let o = r.owner();
    let ed = r.editor(&o);
    let (code, _, _) = r.call("GET", SWITCH, Some(&ed), false, None).await;
    assert_eq!(code, 403, "owner only");
    let (code, _, body) = r.call("GET", SWITCH, Some(&o), false, None).await;
    assert_eq!(
        (code, parse(&body)["passphrase"].clone()),
        (200, true.into())
    );
    let off = r#"{"passphrase":false}"#;
    let (code, _, _) = r.call("PUT", SWITCH, Some(&o), true, Some(off)).await;
    assert_eq!(code, 401, "the switch needs step-up");
    let up = r.step_up(&o);
    let (code, _, _) = r.call("PUT", PHRASE, Some(&up), true, Some(GOOD)).await;
    assert_eq!(code, 200);
    let edu = r.step_up(&ed);
    let (code, _, _) = r.call("PUT", SWITCH, Some(&edu), true, Some(off)).await;
    assert_eq!(code, 403);
    let (code, _, _) = r.call("PUT", SWITCH, Some(&up), true, Some(off)).await;
    assert_eq!(code, 200);
    assert_eq!(ways(&r, &up).await["policy"]["on"], false);
    let (code, _, body) = r.call("PUT", PHRASE, Some(&up), true, Some(GOOD)).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (403, Some("passphrase_off"))
    );
    assert_eq!(live_rows(&r), 1, "off deletes nothing");
    let on = r#"{"passphrase":true}"#;
    let (code, _, body) = r.call("PUT", SWITCH, Some(&up), true, Some(on)).await;
    assert_eq!((code, parse(&body)["rev"].as_i64()), (200, Some(2)));
    let sql = "SELECT count(*) FROM plugin_settings_revs WHERE plugin = 'core:passphrase'";
    let st = &r.booted.state;
    let n = st.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0;
    assert_eq!(n, 2, "each flip is a new revision row");
}
