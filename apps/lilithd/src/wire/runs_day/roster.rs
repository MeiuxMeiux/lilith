//! The day-of [`Roster`] over the host store (see the parent module for the rules).

use lilith_kernel::config::Loaded;
use lilith_plugin_runs::manifest::{Kid, Miss, Person, Role, Roster};
use lilith_store::Store;

use crate::wire::Wiring;

/// Crew assignment + household people over the host store.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct HostRoster {
    store: Store,
    #[cfg(feature = "household")]
    house: Option<lilith_plugin_household::Household>,
}

const ROLE: &str = "SELECT a.role FROM crew_assign a JOIN crew_members m ON m.id = a.member \
    WHERE a.run = ?1 AND m.user = ?2";
const KID: &str = "SELECT guardian_user, display_name, has_allergy, dietary \
    FROM household_dependents WHERE id = ?1";
const CONTACTS: &str = "SELECT id, name, relation, phone FROM household_contacts \
    WHERE guardian_user = ?1 AND removed_at IS NULL ORDER BY created, id";
const PICKUPS: &str = "SELECT id, name, relation FROM household_pickups \
    WHERE guardian_user = ?1 AND active = 1 AND purged_at IS NULL ORDER BY created, id";

impl Roster for HostRoster {
    fn role(&self, member: &str, run: &str) -> Option<Role> {
        let row = self.store.read(|c| c.opt::<(String,)>(ROLE, [run, member]));
        match row.ok()??.0.as_str() {
            "supervisor" | "lead" => Some(Role::Supervisor),
            _ => Some(Role::Helper),
        }
    }
    fn kid(&self, dependent: &str) -> Option<Kid> {
        type Row = (String, String, i64, String);
        let (g, name, flag, tags) = self.store.read(|c| c.opt::<Row>(KID, [dependent])).ok()??;
        let mut allergy: Vec<String> = tags
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(String::from)
            .collect();
        if flag != 0 && allergy.is_empty() {
            allergy.push("allergy".into());
        }
        let contacts = self
            .store
            .read(|c| c.all::<(String, String, String, String)>(CONTACTS, [&g]));
        let pickups = self
            .store
            .read(|c| c.all::<(String, String, String)>(PICKUPS, [&g]));
        let person = |(id, name, relation, phone)| Person {
            id,
            name,
            relation,
            phone,
        };
        Some(Kid {
            name,
            allergy,
            contacts: contacts
                .unwrap_or_default()
                .into_iter()
                .map(person)
                .collect(),
            pickups: (pickups.unwrap_or_default().into_iter())
                .map(|(i, n, r)| person((i, n, r, String::new())))
                .collect(),
        })
    }
    #[cfg(feature = "household")]
    fn verify(&self, actor: &str, dependent: &str, code: &str) -> Result<String, Miss> {
        use lilith_plugin_household::Error;
        match self
            .house
            .as_ref()
            .map(|h| h.verify_code(actor, dependent, code))
        {
            Some(Ok((id, _))) => Ok(id),
            Some(Err(Error::Limited)) => Err(Miss::Limited),
            _ => Err(Miss::Wrong),
        }
    }
    #[cfg(not(feature = "household"))]
    fn verify(&self, _actor: &str, _dependent: &str, _code: &str) -> Result<String, Miss> {
        Err(Miss::Wrong)
    }
}

/// The roster over `store` (household service built when compiled in).
pub fn roster(store: &Store, _loaded: &Loaded, _wiring: &Wiring) -> HostRoster {
    HostRoster {
        store: store.clone(),
        #[cfg(feature = "household")]
        house: crate::wire::household::service(store, _loaded, _wiring).ok(),
    }
}
