//! Votes rig: comments on at the Nocturne root, votes up/down there, reactions
//! `heart` + `eyes` there, a roomy vote limiter, and the raw store for drift tests.

use lilith_plugin_community::comments::Limiter;
use lilith_plugin_community::{Comments, Mode, Target, Votes};
use lilith_store::Store;

use super::{new, rig_on, store, text, Manual, ADA, BO};

pub const CY: &str = "member-cy";
/// Writes the vote targets and never votes (no self-votes, W4-04).
pub const DEE: &str = "member-dee";

pub struct VoteRig {
    pub v: Votes,
    pub c: Comments,
    pub clock: Manual,
    pub store: Store,
}

/// Configure `c` for voting at the root and wrap it.
pub fn votes_over(c: &Comments, clock: &Manual) -> Votes {
    c.set_comments("nocturne", true).unwrap();
    let clk = clock.clone();
    let v = Votes::new(c.clone()).with_limiter(Limiter::new(
        100_000,
        60_000,
        std::sync::Arc::new(move || clk.now()),
    ));
    v.set_vote_mode("nocturne", Mode::UpDown).unwrap();
    v.set_reactions("nocturne", &["heart", "eyes"]).unwrap();
    v
}

pub fn vrig(name: &str) -> VoteRig {
    let s = store(name);
    let (c, clock) = rig_on(s.clone(), &[ADA, BO, CY, DEE]);
    let v = votes_over(&c, &clock);
    VoteRig {
        v,
        c,
        clock,
        store: s,
    }
}

/// A fresh public comment on `docs` by [`DEE`] as a vote target.
pub fn comment(r: &VoteRig, t: &str) -> Target {
    Target::Comment(dee(&r.c, "docs", t))
}

/// Post a top-level comment on `node` as [`DEE`]; returns its id.
pub fn dee(c: &Comments, node: &str, t: &str) -> String {
    c.post(&new(node, None, DEE, text(t))).unwrap()
}
