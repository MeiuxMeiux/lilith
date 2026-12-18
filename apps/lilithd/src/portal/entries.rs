//! The portal home's entries for one user: every enabled plugin's `[[portal]]` entries the
//! user may open now. A gated entry asks `rbac::can` live (an inactive or unregistered perm
//! is held by nobody); a disabled plugin offers nothing; order, then label.

use lilith_auth::rbac;
use lilith_store::Ulid;
use serde_json::{json, Value};

use crate::state::AppState;

/// The entries `user` sees right now, sorted, as `{plugin, id, label, href, blurb, icon}`.
pub fn for_user(st: &AppState, user: Ulid) -> Result<Vec<Value>, String> {
    let mut rows = Vec::new();
    for p in st.compiled.iter() {
        let Ok((m, _)) = lilith_sdk::Manifest::parse(p.manifest()) else {
            continue;
        };
        if m.portal.is_empty() || !st.plugins.is_enabled(&m.id).map_err(|e| e.to_string())? {
            continue;
        }
        for e in &m.portal {
            if let Some(perm) = &e.perm {
                let may = st.store.read(|c| Ok(rbac::can(c, user, perm)));
                if !may.map_err(|e| e.to_string())?.map_err(|e| e.to_string())? {
                    continue;
                }
            }
            let key = (e.order.unwrap_or(0), e.label.clone());
            let v = json!({ "plugin": m.id, "id": e.id, "label": e.label, "href": e.href,
                "blurb": e.blurb, "icon": e.icon });
            rows.push((key, v));
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(rows.into_iter().map(|r| r.1).collect())
}
