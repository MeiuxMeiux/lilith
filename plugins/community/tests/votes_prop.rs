//! N7-02 property test (seeded): random vote / react / shadow sequences keep the
//! cached counters equal to an independent model and to a recount.
mod common;

use std::collections::HashMap;

use common::moderation::{modrig, MO};
use common::votes::votes_over;
use common::{new, text, ADA, BO};
use lilith_plugin_community::Target;

/// xorshift64*: a tiny seeded generator (no dependency, same sequence every run).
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

#[test]
fn random_sequences_keep_counters_exact() {
    for seed in [1_u64, 7, 42, 0x5eed, 0xdead_beef] {
        let m = modrig(&format!("v-prop-{seed}"));
        let v = votes_over(&m.c, &m.clock);
        let targets = [
            Target::Comment(m.c.post(&new("docs", None, MO, text("a"))).unwrap()),
            Target::Comment(m.c.post(&new("guides", None, MO, text("b"))).unwrap()),
            Target::Node("blog".into()),
        ];
        let members = [ADA, BO, "member-newbie"];
        let codes = ["heart", "eyes"];
        // Model: (member, target) -> vote; (member, target, code) -> on; shadowed set.
        let mut votes: HashMap<(usize, usize), (i8, bool)> = HashMap::new();
        let mut reacts: HashMap<(usize, usize, usize), (bool, bool)> = HashMap::new();
        let mut shadow = [false; 3];
        let mut rng = Rng(seed);
        for step in 0..300 {
            let (who, t) = (rng.pick(3), rng.pick(3));
            match rng.pick(10) {
                0 => {
                    let r = if shadow[who] {
                        m.c.unshadow(MO, members[who], "lift")
                    } else {
                        m.c.shadow_limit(MO, members[who], "limit", None)
                    };
                    r.unwrap();
                    shadow[who] = !shadow[who];
                }
                1..=6 => {
                    let val = if rng.pick(2) == 0 { 1 } else { -1 };
                    let got = v.vote(members[who], &targets[t], val).unwrap();
                    let e = votes.entry((who, t)).or_insert((0, false));
                    *e = (if e.0 == val { 0 } else { val }, shadow[who]);
                    assert_eq!(got, e.0, "seed {seed} step {step}");
                }
                _ => {
                    let k = rng.pick(2);
                    let on = v.react(members[who], &targets[t], codes[k]).unwrap();
                    let e = reacts.entry((who, t, k)).or_insert((false, false));
                    *e = (!e.0, shadow[who]);
                    assert_eq!(on, e.0);
                }
            }
        }
        for (ti, t) in targets.iter().enumerate() {
            let pub_votes = votes.iter().filter(|((_, x), (_, s))| *x == ti && !s);
            let up = pub_votes.clone().filter(|(_, (v, _))| *v == 1).count();
            let down = pub_votes.filter(|(_, (v, _))| *v == -1).count();
            let got = v.tally(t).unwrap();
            assert_eq!((got.up, got.down), (up as i64, down as i64), "seed {seed}");
            for (k, code) in codes.iter().enumerate() {
                let n = reacts
                    .iter()
                    .filter(|((_, x, c), (on, s))| *x == ti && *c == k && *on && !s)
                    .count() as i64;
                let have = got.reactions.iter().find(|(c, _)| c == code);
                assert_eq!(have.map_or(0, |h| h.1), n, "seed {seed} {code}");
            }
        }
        assert_eq!(v.recount().unwrap(), 0, "seed {seed}: cache == recount");
    }
}
