//! Switch the live database to a restored file (card O5-09b): owner-only, logged, and
//! the old file is never overwritten, moved or deleted. [`Switcher::plan`] builds a
//! typed [`SwitchPlan`] for the owner; [`Switcher::switch`] needs an [`OwnerStepUp`]
//! (live owner role + step-up < 5 minutes) and a verified file, then in one transaction
//! inserts a `backups_switches` row, records the audit event ([`SWITCH_ACTION`]) and
//! appends one line to the pointer file the host reads at next boot ([`active_path`]).
//! There is no in-process hot swap. Switching back is just another switch.
//!
//! The proof cannot be forged (private field, built only from an auth session):
//! ```compile_fail
//! let p = lilith_plugin_backups::OwnerStepUp { user: lilith_store::Ulid::new(), _seal: () };
//! ```

mod apply;
mod plan;

use std::path::PathBuf;

use lilith_auth::rbac;
use lilith_auth::session::Session;
use lilith_store::{Conn, Store, Ulid};

use crate::{Error, Result};

pub use apply::{active_path, Switched};

/// Audit action recorded for every switch.
pub const SWITCH_ACTION: &str = "backups.switch";

/// Proof that the caller is an owner (checked live) with a fresh passkey step-up.
/// Only [`Switcher::owner_step_up`] makes one; not `Clone`, so it lives for one request.
#[derive(Debug)]
pub struct OwnerStepUp {
    user: Ulid,
    _seal: (),
}

impl OwnerStepUp {
    /// The owner this proof was issued for.
    pub fn user(&self) -> Ulid {
        self.user
    }
}

/// Why the restored file may be switched to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verified {
    /// A `drill_ok` drill wrote this file and it re-verifies now.
    Drill { drill_id: String, run_id: String },
    /// `integrity_check` and the row counts of `run_id` pass now.
    Checked { run_id: String },
    /// It was the live file before an earlier switch and `integrity_check` passes now.
    PreviouslyLive,
}

impl Verified {
    /// Short label stored in `backups_switches.verified`.
    pub fn label(&self) -> String {
        match self {
            Self::Drill { drill_id, .. } => format!("drill:{drill_id}"),
            Self::Checked { run_id } => format!("checked:{run_id}"),
            Self::PreviouslyLive => "previously_live".into(),
        }
    }
}

/// What a switch would do, shown to the owner before they approve it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchPlan {
    pub live: PathBuf,
    pub live_sha256: String,
    pub new: PathBuf,
    pub new_sha256: String,
    /// `None`: not verified, the switch will be refused (`refusal` says why).
    pub verified: Option<Verified>,
    pub refusal: Option<String>,
}

/// One switch, handed to [`SwitchAudit`] inside the switch transaction.
#[derive(Debug, Clone, Copy)]
pub struct SwitchChange<'a> {
    pub id: &'a str,
    pub actor: &'a str,
    pub old_path: &'a str,
    pub new_path: &'a str,
    pub new_sha256: &'a str,
}

/// Records a switch on the caller's connection, in the same transaction as its row.
pub trait SwitchAudit {
    fn record(&self, c: &Conn<'_>, change: &SwitchChange<'_>) -> lilith_store::Result<()>;
}

/// Plans and applies switches for the database the host booted from (`live`).
#[derive(Debug, Clone)]
pub struct Switcher {
    store: Store,
    live: PathBuf,
    pointer: PathBuf,
}

impl Switcher {
    /// `store` is open on `live`; `pointer` is the append-only file the host reads at
    /// boot (no extension needed; it is created on the first switch).
    pub fn new(store: Store, live: impl Into<PathBuf>, pointer: impl Into<PathBuf>) -> Self {
        Self {
            store,
            live: live.into(),
            pointer: pointer.into(),
        }
    }

    /// Build the owner proof from an auth session: live owner role + fresh step-up,
    /// else [`Error::NotOwner`] or [`Error::StepUpRequired`].
    pub fn owner_step_up(&self, s: &Session) -> Result<OwnerStepUp> {
        let role = self.store.read(|c| Ok(rbac::role_of(c, s.user)))?;
        match role {
            Ok(r) if r == rbac::OWNER => {}
            Ok(_) | Err(rbac::Error::UnknownUser(_) | rbac::Error::Forbidden(_)) => {
                return Err(Error::NotOwner)
            }
            Err(e) => return Err(Error::Auth(e.to_string())),
        }
        if !s.stepped_up() {
            return Err(Error::StepUpRequired);
        }
        Ok(OwnerStepUp {
            user: s.user,
            _seal: (),
        })
    }
}
