//! DD-17 staff-role kit for sec_runs_roles.rs: the seeded staff roles and the refusal check.

use crate::rig::{Rig, Who};

/// The runs plugin's own seeded staff roles (G2 closed: no copy, so a role change is tested).
pub use lilith_plugin_runs::roles::ROLES;

pub async fn denied(r: &Rig, w: &Who, m: &str, url: &str, body: &str) {
    let (code, _, t) = r.call(m, url, Some(w), true, Some(body)).await;
    assert!(
        matches!(code, 401 | 403 | 404),
        "{m} {url} as staff role: {code} {t}"
    );
}
