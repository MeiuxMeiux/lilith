//! Boot re-registers the permissions of enabled plugins: a permission a newer build
//! declares (here simulated by switching one inert) is live again after a restart, with
//! no disable/enable round trip. Disabled plugins stay inert.

use crate::rig;

use lilith_auth::rbac;
use rig::{reboot, rig, Rig};

fn can(r: &Rig, user: lilith_store::Ulid, perm: &str) -> bool {
    let st = &r.booted.state.store;
    st.read(|c| Ok(rbac::can(c, user, perm).unwrap())).unwrap()
}

fn set_active(r: &Rig, perm: &str, on: i64) {
    let q = "UPDATE rbac_permissions SET active = ?2 WHERE id = ?1";
    let st = &r.booted.state.store;
    st.write(|c| c.execute(q, lilith_store::params![perm, on]))
        .unwrap();
}

#[test]
fn boot_syncs_enabled_plugin_permissions() {
    let r = rig();
    r.booted.state.plugins.enable("echo").unwrap();
    let owner = r.owner().user;
    assert!(can(&r, owner, "echo.share.manage"));
    set_active(&r, "echo.share.manage", 0);
    assert!(
        !can(&r, owner, "echo.share.manage"),
        "older install: missing"
    );

    let Rig { dir, booted, app } = r;
    drop((booted, app));
    let r = reboot(dir);
    assert!(can(&r, owner, "echo.share.manage"), "synced at boot");

    r.booted.state.plugins.disable("echo").unwrap();
    let Rig { dir, booted, app } = r;
    drop((booted, app));
    let r = reboot(dir);
    assert!(!can(&r, owner, "echo.share"), "disabled plugin stays inert");
}
