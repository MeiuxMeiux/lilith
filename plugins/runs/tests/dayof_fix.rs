//! Day-of fixtures (DD-08), shared via `#[path]`: a fake roster (assignment, household
//! people, pickup codes), confirmed Nocturne seats, an op key and a notice reader.
#![allow(dead_code, missing_debug_implementations)]

#[path = "common/mod.rs"]
mod common;
pub use common::*;

use lilith_plugin_runs::manifest::{Kid, Miss, Person, Role, Roster};
use lilith_plugin_runs::menu::Op;
use lilith_plugin_runs::tx::Ask;

/// "sam" supervises, "hal" helps every run; "rex" is still assigned as a supervisor but
/// lost the role (the fake host gives him no permission); anyone else is not assigned. Pickup "p1"
/// has code 4321; code "spam" answers rate-limited.
pub struct Desk;

impl Roster for Desk {
    fn role(&self, m: &str, _run: &str) -> Option<Role> {
        match m {
            "sam" | "rex" => Some(Role::Supervisor),
            "hal" => Some(Role::Helper),
            _ => None,
        }
    }
    fn kid(&self, dep: &str) -> Option<Kid> {
        let p = |id: &str, phone: &str| Person {
            id: id.into(),
            name: format!("Nocturne {id}"),
            relation: "aunt".into(),
            phone: phone.into(),
        };
        Some(Kid {
            name: format!("Kid {dep}"),
            allergy: vec!["peanut".into()],
            contacts: vec![p("c1", "555-0100")],
            pickups: vec![p("p1", ""), p("p2", "")],
        })
    }
    fn verify(&self, _a: &str, _d: &str, code: &str) -> Result<String, Miss> {
        match code {
            "4321" => Ok("p1".into()),
            "spam" => Err(Miss::Limited),
            _ => Err(Miss::Wrong),
        }
    }
}

pub fn op(key: &str) -> Op {
    Op {
        client: "phone-1".into(),
        key: key.into(),
    }
}

/// A confirmed seat for `dep` (guardian = the part before "-kid").
pub fn seat(g: &Rig, run: &str, dep: &str) -> String {
    let guardian = dep.split("-kid").next().unwrap();
    let ask = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    let s = g.r.hold(run, guardian, &ask).unwrap();
    g.pass(dep);
    g.r.confirm(&s.id, guardian).unwrap();
    s.id
}

/// An open run from the Nocturne Sunday template with a `block`-minute block.
pub fn run_of(g: &Rig, block: u32) -> String {
    g.r.set_booking(true).unwrap();
    let id = g.r.add_template(&sunday(block)).unwrap();
    let runs = g.r.generate(&id).unwrap();
    let e = serde_json::from_str(r#"{"open": true}"#).unwrap();
    g.r.edit_run(&runs[0], &e).unwrap();
    runs[0].clone()
}

/// (scope, guardian, kind) of every notice, in order.
pub fn notices(g: &Rig) -> Vec<(String, String, String)> {
    let c = rusqlite::Connection::open(g.dir.path().join("runs.sqlite3")).unwrap();
    let mut st = c
        .prepare("SELECT run_id, guardian, kind FROM runs_notices ORDER BY id")
        .unwrap();
    st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}
