//! DS-21: with every compiled plugin enabled, the built-in editor holds exactly the
//! content, media-upload and event-edit permissions among core and the site plugins
//! (content, media, events, mail, calendar, intake): nothing to do with users, roles,
//! settings, keys, plugins, audit, mail, calendar or intake.

use crate::rig;

use std::collections::BTreeSet;

use lilith_auth::rbac;
use rig::rig;

const SITE: &[&str] = &[
    "core", "content", "media", "events", "mail", "calendar", "intake",
];
const EDITOR: &[&str] = &[
    "content.view",
    "content.edit",
    "content.publish",
    "media.upload",
    "events.edit",
];

#[test]
fn editor_edits_content_media_and_events_and_nothing_else() {
    let r = rig();
    r.enable_all();
    let owner = r.owner();
    let editor = r.editor(&owner).user;
    let st = &r.booted.state;
    let sql = "SELECT id, owner FROM rbac_permissions WHERE active = 1";
    let perms: Vec<(String, String)> = st.store.read(|c| c.all(sql, [])).unwrap();
    let site: Vec<&String> = perms
        .iter()
        .filter(|(_, o)| SITE.contains(&o.as_str()))
        .map(|(id, _)| id)
        .collect();
    assert!(
        site.iter().any(|p| *p == "users.manage"),
        "core perms listed"
    );
    let can = |p: &str| {
        st.store
            .read(|c| Ok(rbac::can(c, editor, p)))
            .unwrap()
            .unwrap()
    };
    let held: BTreeSet<&str> = site.iter().map(|p| p.as_str()).filter(|p| can(p)).collect();
    let want: BTreeSet<&str> = EDITOR
        .iter()
        .copied()
        .filter(|p| site.iter().any(|s| s == p))
        .collect();
    assert_eq!(
        held, want,
        "editor holds exactly content/media/events edits"
    );
    for p in ["content.edit", "content.publish", "events.edit"] {
        assert!(held.contains(p), "{p} registered and held");
    }
    #[cfg(feature = "media")]
    assert!(held.contains("media.upload"));
    for p in [
        "users.invite",
        "users.manage",
        "roles.manage",
        "settings.edit",
        "plugins.manage",
        "audit.view",
        "events.manage",
        "mail.send",
        "mail.settings",
        "calendar.manage",
        "intake.manage",
    ] {
        assert!(!can(p), "editor never holds {p}");
    }
}
