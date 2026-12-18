//! W4-04 recount-on-write: after every one of a seeded run of random votes (switches,
//! same-value toggles, self-vote refusals) the cached counters equal
//! `SELECT COUNT(*)` over the vote rows, checked straight in SQL.
mod common;

use common::votes::{comment, vrig, VoteRig, CY, DEE};
use common::{ADA, BO};
use lilith_plugin_community::{Error, Target};

/// xorshift64*: seeded, same sequence every run.
struct Rng(u64);
impl Rng {
    fn pick(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let x = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33;
        usize::try_from(x).unwrap() % n
    }
}

fn kind_id(t: &Target) -> (&'static str, String) {
    match t {
        Target::Comment(id) => ("comment", id.clone()),
        Target::Node(id) => ("node", id.clone()),
    }
}

/// (cached up, cached down, counted up, counted down) for `t`, all from SQL.
fn sql(r: &VoteRig, t: &Target) -> (i64, i64, i64, i64) {
    let (k, id) = kind_id(t);
    let cached = "SELECT COALESCE((SELECT n FROM community_counters
                   WHERE target_kind = ?1 AND target_id = ?2 AND key = ?3), 0)";
    let counted = "SELECT COUNT(*) FROM community_votes WHERE target_kind = ?1
                   AND target_id = ?2 AND value = ?3 AND shadow = 0";
    r.store
        .read(|c| {
            let up: (i64,) = c.one(cached, [k, id.as_str(), "up"])?;
            let down: (i64,) = c.one(cached, [k, id.as_str(), "down"])?;
            let cu: (i64,) = c.one(counted, [k, id.as_str(), "1"])?;
            let cd: (i64,) = c.one(counted, [k, id.as_str(), "-1"])?;
            Ok((up.0, down.0, cu.0, cd.0))
        })
        .unwrap()
}

#[test]
fn counters_equal_vote_rows_after_every_random_write() {
    let r = vrig("v-tx");
    let targets = [
        comment(&r, "one"),
        comment(&r, "two"),
        comment(&r, "three"),
        Target::Node("docs".into()),
    ];
    let members = [ADA, BO, CY, DEE];
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let (mut toggles, mut refused) = (0, 0);
    for step in 0..400 {
        let t = &targets[rng.pick(targets.len())];
        let m = members[rng.pick(members.len())];
        let v: i8 = if rng.pick(2) == 0 { 1 } else { -1 };
        let had = r.v.vote_of(m, t).unwrap();
        match r.v.vote(m, t, v) {
            Ok(now) => {
                let want = if had == v { 0 } else { v };
                assert_eq!(now, want, "step {step}: same value toggles off");
                toggles += usize::from(now == 0);
            }
            Err(Error::Bad(_)) if m == DEE && matches!(t, Target::Comment(_)) => refused += 1,
            Err(e) => panic!("step {step}: {e:?}"),
        }
        for t in &targets {
            let (up, down, cu, cd) = sql(&r, t);
            assert_eq!(
                (up, down),
                (cu, cd),
                "step {step}: counters == COUNT(votes)"
            );
        }
    }
    assert!(
        toggles > 10 && refused > 10,
        "run covered toggles {toggles}, self {refused}"
    );
    assert_eq!(r.v.recount().unwrap(), 0, "nothing drifted");
}
