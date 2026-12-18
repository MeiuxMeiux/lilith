//! W5-08 members on the live app: a pre-members DB gains the member tables on boot (other
//! rows untouched); sign-up is 404 while off; on, begin+finish with a SoftKey makes a
//! `member`, who gets 403 on admin routes; profile PUT needs CSRF; delete needs a fresh
//! step-up, then revokes sessions and queues one scrub; the scrub UPDATEs, never DELETEs.

mod members_kit;
use crate::rig;

use lilith_auth::members::PLUGIN;
use lilith_auth::rbac;
use lilith_store::{migrate, Store};
use lilithd::audit::ChainHook;
use members_kit::{count, fields, post_begin, rig, sign_up, switch};
use rig::{parse, reboot};
use serde_json::json;

#[tokio::test]
async fn existing_db_gains_member_tables_and_keeps_its_rows() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lilith.toml"), rig::TOML).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    std::fs::write(dir.path().join("dist/li-admin-shell.js"), rig::SHELL_JS).unwrap();
    let db_dir = dir.path().join("data/db");
    std::fs::create_dir_all(&db_dir).unwrap();
    let db = db_dir.join("lilith.sqlite");
    let old = lilithd::boot::migrations().unwrap().into_iter();
    let old: Vec<_> = old.filter(|m| m.plugin() != PLUGIN).collect();
    migrate::run(&db, &old).unwrap();
    let store = Store::open(&db).unwrap();
    let owner = rbac::in_tx(&store, |c| {
        rbac::create_first_owner(c, &ChainHook, "Nocturne Owner")
    })
    .unwrap();
    let probe = "SELECT COUNT(*) FROM sqlite_master WHERE name = 'member_profiles'";
    let (n,): (i64,) = store.read(|c| c.one(probe, [])).unwrap();
    assert_eq!(n, 0, "the old DB has no member tables");
    drop(store);

    let r = reboot(dir);
    assert_eq!(count(&r, probe), 1, "boot added member_profiles");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM member_settings"), 1);
    assert_eq!(
        count(&r, "SELECT COUNT(*) FROM users"),
        1,
        "users untouched"
    );
    let q = format!("SELECT COUNT(*) FROM users WHERE id = '{owner}' AND role = 'owner'");
    assert_eq!(count(&r, &q), 1, "the owner row is unchanged");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM member_profiles"), 0);
}

#[tokio::test]
async fn sign_up_is_404_while_off_and_makes_a_member_when_on() {
    let r = rig();
    let owner = r.owner();
    let (code, _) = fields(&r, "198.51.100.7").await;
    assert_eq!(code, 404, "closed GET");
    let users = count(&r, "SELECT COUNT(*) FROM users");

    switch(&r, &owner, true).await;
    let (code, _, text) = r
        .call("GET", members_kit::SWITCH, Some(&owner), false, None)
        .await;
    assert_eq!((code, parse(&text)), (200, json!({ "open": true })));
    let user = sign_up(&r, "198.51.100.8", "lune").await;
    let q = format!("SELECT COUNT(*) FROM users WHERE id = '{user}' AND role = 'member'");
    assert_eq!(count(&r, &q), 1, "sign-up only ever grants member");
    let q = format!(
        "SELECT COUNT(*) FROM member_profiles WHERE user_id = '{user}' AND status = 'active'"
    );
    assert_eq!(count(&r, &q), 1);
    assert_eq!(count(&r, "SELECT COUNT(*) FROM users"), users + 1);

    // A member is no admin; the switch itself is settings.edit.
    let m = r.who(user);
    let (code, _, _) = r
        .call("GET", "/admin/api/users", Some(&m), false, None)
        .await;
    assert_eq!(code, 403);
    let off = json!({ "open": false }).to_string();
    let put = r.call("PUT", members_kit::SWITCH, Some(&m), true, Some(&off));
    assert_eq!(put.await.0, 403);

    // Closed between the form and the post: an honest post is a 404, nothing made.
    let (_, f) = fields(&r, "198.51.100.9").await;
    switch(&r, &owner, false).await;
    let (code, b) = post_begin(&r, "198.51.100.9", &f, "vale").await;
    assert_eq!(code, 404, "{b}");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM users"), users + 1);
}

#[tokio::test]
async fn profile_put_needs_csrf_and_delete_needs_step_up_then_scrubs() {
    let r = rig();
    let owner = r.owner();
    switch(&r, &owner, true).await;
    let user = sign_up(&r, "198.51.100.10", "mira").await;
    let m = r.who(user);
    let (code, _, text) = r
        .call("GET", "/admin/api/account/profile", Some(&m), false, None)
        .await;
    assert_eq!((code, parse(&text)["handle"].clone()), (200, json!("mira")));
    let edit = json!({ "display_name": "Mira N", "bio": "hi" }).to_string();
    let url = "/admin/api/account/profile";
    assert_eq!(
        r.call("PUT", url, Some(&m), false, Some(&edit)).await.0,
        403
    );
    assert_eq!(r.call("PUT", url, Some(&m), true, Some(&edit)).await.0, 200);

    let users = count(&r, "SELECT COUNT(*) FROM users");
    let profiles = count(&r, "SELECT COUNT(*) FROM member_profiles");
    let (code, _, text) = r
        .call("DELETE", "/admin/api/account", Some(&m), true, None)
        .await;
    assert_eq!((code, parse(&text)), (403, json!({ "error": "step_up" })));
    let fresh = r.step_up(&m);
    let (code, _, text) = r
        .call("DELETE", "/admin/api/account", Some(&fresh), true, None)
        .await;
    assert_eq!(code, 200, "{text}");
    let q = format!(
        "SELECT COUNT(*) FROM jobs WHERE kind = 'auth.member.scrub' AND idem_key = '{user}'"
    );
    assert_eq!(count(&r, &q), 1, "scrub queued once");
    let live =
        format!("SELECT COUNT(*) FROM sessions WHERE user_id = '{user}' AND revoked_ms IS NULL");
    assert_eq!(count(&r, &live), 0, "every session revoked");
    let gone = r.call("GET", url, Some(&fresh), false, None).await.0;
    assert_eq!(gone, 401, "the revoked session is dead");

    let t = lilithd::wire::members::jobs::tick(&r.booted.state).unwrap();
    assert_eq!(t.scrubbed, 1);
    let q = format!(
        "SELECT COUNT(*) FROM member_profiles WHERE user_id = '{user}' AND status = 'scrubbed'
         AND email IS NULL AND handle IS NULL"
    );
    assert_eq!(count(&r, &q), 1, "PII updated away");
    assert_eq!(
        count(&r, "SELECT COUNT(*) FROM users"),
        users,
        "no row deleted"
    );
    assert_eq!(count(&r, "SELECT COUNT(*) FROM member_profiles"), profiles);
    let again = lilithd::wire::members::jobs::tick(&r.booted.state).unwrap();
    assert_eq!(again.scrubbed, 0, "scrubbed members are not re-queued");
}
