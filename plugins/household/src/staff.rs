//! Staff list: every household with flags only (no sealed detail), contact and active
//! pickup counts. Each household shown writes an access-log view row.

use crate::access::{put, Kind};
use crate::kids::kids_of;
use crate::model::{Kid, Result};
use crate::Household;

/// One household as staff see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub guardian: String,
    pub name: String,
    pub kids: Vec<Kid>,
    pub contacts: i64,
    pub pickups: i64,
}

impl Household {
    /// Households whose guardian or kid name contains `q` (case-insensitive; all when
    /// empty), at most 200. `name` resolves a guardian's display name.
    pub fn households(
        &self,
        actor: &str,
        q: &str,
        name: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Vec<Row>> {
        let q = q.trim().to_lowercase();
        let guardians: Vec<(String,)> = self.db.read(|c| {
            c.all(
                "SELECT guardian_user FROM household_dependents UNION \
                 SELECT guardian_user FROM household_contacts UNION \
                 SELECT guardian_user FROM household_pickups ORDER BY 1",
                [],
            )
        })?;
        let now = self.now();
        let mut out = Vec::new();
        for (g,) in guardians {
            let gname = name(&g).unwrap_or_default();
            let row = self.db.write(|c| {
                let kids = kids_of(c, &g)?;
                let hit = q.is_empty()
                    || gname.to_lowercase().contains(&q)
                    || kids.iter().any(|k| k.display_name.to_lowercase().contains(&q));
                if !hit {
                    return Ok(None);
                }
                let (contacts,) = c.one::<(i64,)>(
                    "SELECT COUNT(*) FROM household_contacts WHERE guardian_user = ?1 \
                     AND removed_at IS NULL",
                    [&g],
                )?;
                let (pickups,) = c.one::<(i64,)>(
                    "SELECT COUNT(*) FROM household_pickups WHERE guardian_user = ?1 AND active = 1",
                    [&g],
                )?;
                put(c, now, actor, &g, "household.list", Kind::View, "")?;
                Ok(Some(Row { guardian: g.clone(), name: gname.clone(), kids, contacts, pickups }))
            })?;
            out.extend(row);
            if out.len() >= 200 {
                break;
            }
        }
        Ok(out)
    }
}
