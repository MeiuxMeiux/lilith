//! The roster service: members (optional user link), certs (one per kind; a renewal moves
//! the expiry and logs the old one), and the cleaned roster view the admin panel reads.

use std::sync::Arc;

use lilith_store::{Conn, PluginStore, Ulid};
use serde::Serialize;

use crate::config::{self, Cfg, Kind};
use crate::model::{Cert, Clock, Error, Member, Result};
use crate::ports::Runs;

/// The crew service over its walled store and the host's runs source.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct Roster {
    pub(crate) store: PluginStore,
    pub(crate) runs: Arc<dyn Runs>,
    pub(crate) clock: Clock,
}

#[derive(Debug, Clone, Serialize)]
pub struct Tiers {
    pub adult: String,
    pub junior: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub tiers: Tiers,
    pub kinds: Vec<Kind>,
    pub roles: Vec<String>,
    pub members: Vec<Member>,
}

struct Row6(String, Option<String>, String, String, String, Option<i64>);

impl lilith_store::FromRow for Row6 {
    fn from_row(r: &lilith_store::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self(
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get(3)?,
            r.get(4)?,
            r.get(5)?,
        ))
    }
}

pub(crate) fn members(t: &Conn<'_>) -> lilith_store::Result<Vec<Member>> {
    let rows: Vec<Row6> = t.all(
        "SELECT id, user, name, tier, phone, archived_ms FROM crew_members ORDER BY name, id",
        [],
    )?;
    let certs: Vec<(String, String, String, String)> = t.all(
        "SELECT id, member, kind, expires FROM crew_certs ORDER BY kind",
        [],
    )?;
    let cert = |c: &(String, String, String, String)| Cert {
        id: c.0.clone(),
        kind: c.2.clone(),
        expires: c.3.clone(),
    };
    Ok(rows
        .into_iter()
        .map(|Row6(id, user, name, tier, phone, gone)| Member {
            archived: gone.is_some(),
            certs: certs.iter().filter(|c| c.1 == id).map(cert).collect(),
            id,
            user,
            name,
            tier,
            phone,
        })
        .collect())
}

/// A member's name (trimmed), tier and phone, checked: the add and edit rule.
pub(crate) fn check<'a>(name: &'a str, tier: &str, phone: &str) -> Result<&'a str> {
    let name = name.trim();
    if name.is_empty() || name.len() > 80 || phone.len() > 32 {
        return Err(Error::Invalid("name or phone".into()));
    }
    if tier != "adult" && tier != "junior" {
        return Err(Error::Invalid("tier".into()));
    }
    Ok(name)
}

impl Roster {
    pub fn new(store: PluginStore, runs: Arc<dyn Runs>, clock: Clock) -> Self {
        Self { store, runs, clock }
    }

    pub fn config(&self) -> Result<Cfg> {
        Ok(self.store.read(config::load)?)
    }

    pub fn view(&self) -> Result<View> {
        Ok(self.store.read(|t| {
            let c = config::load(t)?;
            Ok(View {
                tiers: Tiers {
                    adult: c.tier_adult,
                    junior: c.tier_junior,
                },
                kinds: c.kinds,
                roles: c.roles,
                members: members(t)?,
            })
        })?)
    }

    pub fn add_member(
        &self,
        name: &str,
        tier: &str,
        phone: &str,
        user: Option<&str>,
    ) -> Result<Member> {
        let name = check(name, tier, phone)?;
        let id = Ulid::new().to_string();
        let now = (self.clock)();
        self.store.write(|t| {
            t.execute(
                "INSERT INTO crew_members (id, user, name, tier, phone, created_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (&id, user, name, tier, phone.trim(), now),
            )
        })?;
        let user = user.map(String::from);
        Ok(Member {
            id,
            user,
            name: name.into(),
            tier: tier.into(),
            phone: phone.trim().into(),
            archived: false,
            certs: vec![],
        })
    }
}
