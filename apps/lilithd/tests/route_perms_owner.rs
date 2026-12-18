//! W3-04c (split from route_perms_lits.rs): `community.moderate` is registered once, by its
//! plugin manifest, and the role matrix grants it to owner, admin and moderator only.
use crate::rig;
use lilith_auth::rbac;
use lilithd::audit::ChainHook;

#[test]
fn community_moderate_is_plugin_owned_and_role_scoped() {
    let r = rig::rig();
    r.enable_all(); // W5-08z: plugin `[[permissions]]` register on enable
    let store = &r.booted.state.store;
    let mp = "community.moderate";
    let q = "SELECT owner FROM rbac_permissions WHERE id = ?1";
    let by = store.read(|c| c.all::<(String,)>(q, [mp])).unwrap();
    assert_eq!(by, [("community".to_string(),)], "{mp}");
    let owner = r.owner().user;
    for role in ["owner", "admin", "moderator", "editor", "support", "member"] {
        let new = |c: &lilith_store::Conn<'_>| rbac::create_user(c, &ChainHook, owner, role, role);
        let u = Some(owner).filter(|_| role == "owner");
        let u = u.unwrap_or_else(|| rbac::in_tx(store, new).unwrap());
        let may = store.read(|c| Ok(rbac::can(c, u, mp))).unwrap().unwrap();
        let want = matches!(role, "owner" | "admin" | "moderator");
        assert_eq!(may, want, "{mp}: {role}");
    }
}
