//! DS-21: the product binary's `setup-link [--recovery]` (lilithd::setup::owner_link).
//! No owner: the boot's setup link. Owner exists: refused unless --recovery, which mints
//! an audited recovery link that begins a passkey ceremony for the existing owner.

use crate::rig;

use lilithd::setup::owner_link;
use rig::{parse, reboot, rig, Rig};

async fn begin(r: &Rig, link: &str, name: &str) -> (u16, String) {
    let token = link.split('#').nth(1).unwrap();
    let body = format!(r#"{{"token":"{token}","name":"{name}"}}"#);
    let (code, _, text) = r
        .call("POST", "/admin/api/setup/begin", None, false, Some(&body))
        .await;
    (code, text)
}

fn count(r: &Rig, sql: &str) -> i64 {
    let st = &r.booted.state;
    st.store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
}

#[tokio::test]
async fn no_owner_gives_the_boot_link_and_an_owner_needs_recovery() {
    let r = rig();
    let boot = r
        .booted
        .setup_link
        .clone()
        .expect("empty install prints a link");
    assert_eq!(owner_link(&r.booted, false).unwrap(), boot);
    assert_eq!(
        owner_link(&r.booted, true).unwrap(),
        boot,
        "no owner: setup wins"
    );
    assert!(boot.starts_with("http://localhost:8787/admin/setup#"));

    r.owner();
    let r = reboot(r.dir);
    assert!(r.booted.setup_link.is_none());
    let refused = owner_link(&r.booted, false).unwrap_err();
    assert!(refused.contains("--recovery"), "{refused}");

    let old = owner_link(&r.booted, true).unwrap();
    let link = owner_link(&r.booted, true).unwrap();
    assert!(link.starts_with("http://localhost:8787/admin/setup#"));
    let (code, text) = begin(&r, &old, "Nocturne Owner").await;
    assert_eq!(code, 410, "a new link supersedes the old: {text}");
    let (code, text) = begin(&r, &link, "Someone Else").await;
    assert_eq!(code, 200, "{text}");
    let user = &parse(&text)["options"]["publicKey"]["user"];
    assert_eq!(
        user["name"], "Nocturne Owner",
        "the existing owner, never a new user"
    );
    let (code, _) = begin(&r, &link, "Nocturne Owner").await;
    assert_eq!(code, 410, "single use");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM users"), 1);

    let audited = "SELECT COUNT(*) FROM audit_log WHERE action LIKE 'setup.%'
        AND data LIKE '%Recovery%'";
    assert!(
        count(&r, audited) >= 3,
        "mint x2 + redeem audited as recovery"
    );
    let leak = format!(
        "SELECT COUNT(*) FROM audit_log WHERE data LIKE '%{}%'",
        link.split('#').nth(1).unwrap()
    );
    assert_eq!(count(&r, &leak), 0, "audit never holds the token");
}
