//! W1-06a: enabling mail registers its `[[permissions]]` in live RBAC (default grants
//! reach admin/support, never member); disabling makes them inert; rows are kept.
#![cfg(feature = "mail")]

use crate::rig;

use lilith_auth::rbac;
use lilith_store::Ulid;
use lilithd::audit::ChainHook;
use rig::rig;

fn user(r: &rig::Rig, owner: Ulid, name: &str, role: &str) -> Ulid {
    let st = &r.booted.state;
    rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner, name, role)
    })
    .unwrap()
}

fn can(r: &rig::Rig, who: Ulid, perm: &str) -> bool {
    let st = &r.booted.state;
    st.store
        .read(|c| Ok(rbac::can(c, who, perm)))
        .unwrap()
        .unwrap()
}

fn rows(r: &rig::Rig) -> Vec<(String, bool)> {
    let st = &r.booted.state;
    st.store
        .read(|c| Ok(rbac::plugin_perms(c, "mail")))
        .unwrap()
        .unwrap()
}

#[test]
fn enable_registers_mail_perms_and_disable_makes_them_inert() {
    let r = rig();
    let owner = r.owner().user;
    let admin = user(&r, owner, "Nocturne Admin", "admin");
    let support = user(&r, owner, "Nocturne Support", "support");
    let member = user(&r, owner, "Nocturne Reader", "member");
    let plugins = &r.booted.state.plugins;
    assert!(rows(&r).is_empty(), "nothing registered while disabled");
    assert!(!can(&r, admin, "mail.send"));

    plugins.enable("mail").unwrap();
    let want = [
        "mail.addresses",
        "mail.broadcast",
        "mail.read",
        "mail.reply",
        "mail.send",
        "mail.settings",
        "mail.view",
    ];
    assert_eq!(
        rows(&r),
        want.map(|p| (p.to_string(), true)).to_vec(),
        "every declared permission registered and active"
    );
    // mail.settings (test mode) has no default role: only the owner's "*" holds it.
    assert!(!can(&r, admin, "mail.settings") && can(&r, owner, "mail.settings"));
    for p in want.into_iter().filter(|p| *p != "mail.settings") {
        assert!(can(&r, admin, p), "admin holds {p}");
        assert!(!can(&r, member, p), "member never holds {p}");
        assert!(can(&r, owner, p), "owner holds * ({p})");
    }
    assert!(can(&r, support, "mail.view"));
    assert!(!can(&r, support, "mail.send"));

    plugins.disable("mail").unwrap();
    assert_eq!(
        rows(&r),
        want.map(|p| (p.to_string(), false)).to_vec(),
        "rows kept, inert"
    );
    for p in want {
        assert!(!can(&r, owner, p), "inert: owner loses {p}");
        assert!(!can(&r, admin, p), "inert: admin loses {p}");
    }

    plugins.enable("mail").unwrap();
    assert!(can(&r, admin, "mail.send"), "re-enable restores the grants");
    assert!(!can(&r, member, "mail.send"));
}

#[test]
fn core_namespace_plugin_without_perms_still_enables() {
    let r = rig();
    r.booted.state.plugins.enable("content").unwrap();
    assert!(r.booted.state.plugins.is_enabled("content").unwrap());
}
