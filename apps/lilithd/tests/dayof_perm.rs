//! Day-of routes need `runs.day.view` on top of the crew assignment: a crew member whose
//! role is changed to one without it (still assigned) gets 403 on the day list and on the
//! manifest (allergy flags, guardian phones); the built-in role keeps it by default.
#![cfg(all(feature = "crew", feature = "household"))]

use lilith_auth::rbac;
use lilithd::audit::ChainHook;

use super::dayof_mount::fixture;
use crate::rig::{self, parse};

#[tokio::test]
async fn assigned_crew_loses_the_manifest_with_the_role() {
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    for id in ["runs", "crew", "household"] {
        p.enable(id).unwrap();
    }
    let owner = r.owner();
    let sup = r.editor(&owner);
    let run = fixture(&r, &owner, &[(&sup, "supervisor")]);
    let man = format!("/p/runs/api/day/runs/{run}/manifest");
    let list = "/p/runs/api/day/runs?date=2031-06-06";

    let (code, _, t) = r.call("GET", &man, Some(&sup), false, None).await;
    assert_eq!(code, 200, "editor crew holds runs.day.view by default: {t}");
    assert!(t.contains("+15550100"), "{t}");

    rbac::in_tx(&r.booted.state.store, |c| {
        rbac::create_role(c, &ChainHook, owner.user, "former_crew", &[])?;
        rbac::set_role(c, &ChainHook, owner.user, sup.user, "former_crew")
    })
    .unwrap();

    let (code, _, t) = r.call("GET", &man, Some(&sup), false, None).await;
    assert_eq!(
        (code, parse(&t)["error"].as_str()),
        (403, Some("forbidden")),
        "{t}"
    );
    assert!(!t.contains("+15550100") && !t.contains("peanut"), "{t}");
    let (code, _, t) = r.call("GET", list, Some(&sup), false, None).await;
    assert_eq!(code, 403, "day list: {t}");
}
