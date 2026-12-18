//! Order machine: a seeded property loop. Every random action sequence leaves a legal
//! state, every accepted step is in TRANSITIONS (guards held), every refusal changes
//! nothing, and every change appended exactly one event row.

mod common;

use common::{buyer, rig, tee, usd};
use lilith_pay::{rules, Status as Pay};
use lilith_plugin_commerce::{next, Action, CommerceError, State, ACTIONS, STATES, TRANSITIONS};

/// xorshift64*: deterministic, no dependency.
struct Rng(u64);
impl Rng {
    fn pick(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        usize::try_from(self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33).unwrap() % n
    }
}

const PAYS: &[Pay] = &[
    Pay::Authorized,
    Pay::Captured,
    Pay::Refunded,
    Pay::PartiallyRefunded,
    Pay::Voided,
];

/// Half the time any action at all; half the time a legal forward step (not cancel or
/// void, which the uniform half covers) so the walk reaches deep states.
/// Indices: actions first, then payment steps.
fn roll(rng: &mut Rng, o: &lilith_plugin_commerce::Order) -> usize {
    let all = ACTIONS.len() + PAYS.len();
    let ok = |a: Action| {
        a != Action::Cancel
            && next(o.state(), a).is_ok_and(|t| t.needs_pay.is_none_or(|n| o.pay() == Some(n)))
    };
    let mut legal: Vec<usize> = (0..ACTIONS.len()).filter(|&i| ok(ACTIONS[i])).collect();
    let pays = (0..PAYS.len())
        .filter(|&i| PAYS[i] != Pay::Voided && o.pay().is_some_and(|p| p.can_go(PAYS[i])));
    legal.extend(pays.map(|i| i + ACTIONS.len()));
    if legal.is_empty() || rng.pick(2) == 0 {
        rng.pick(all)
    } else {
        legal[rng.pick(legal.len())]
    }
}

#[test]
fn random_action_sequences_stay_legal() {
    let r = rig();
    let (_, v) = tee(&r, 10_000);
    let none = (rules::Rules::default(), buyer(), rules::History::default());
    let mut seen = std::collections::HashSet::new();
    for seed in 1..=120_u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let o = r.shop.create_order("nocturne-ada", usd()).unwrap();
        r.shop
            .set_line(o, v, 1 + u32::try_from(rng.pick(3)).unwrap())
            .unwrap();
        for _ in 0..40 {
            let before = r.shop.order(o).unwrap();
            let events = r.shop.events(o).unwrap().len();
            let roll = roll(&mut rng, &before);
            if let Some(&to) = PAYS.get(roll.wrapping_sub(ACTIONS.len())) {
                let ok = r.shop.payment(o, to).is_ok();
                let legal = before.pay().is_some_and(|p| p.can_go(to));
                assert_eq!(
                    ok,
                    legal,
                    "seed {seed}: payment {:?} -> {to:?}",
                    before.pay()
                );
                let after = r.shop.order(o).unwrap();
                assert_eq!(after.pay(), if ok { Some(to) } else { before.pay() });
                assert_eq!(after.state(), before.state());
                assert_eq!(r.shop.events(o).unwrap().len(), events + usize::from(ok));
                continue;
            }
            let a = ACTIONS[roll];
            let res = if a == Action::Place {
                r.shop
                    .place(o, &none.0, &none.1, &none.2)
                    .map(|()| State::Placed)
            } else {
                r.shop.act(o, a)
            };
            let after = r.shop.order(o).unwrap();
            assert!(STATES.contains(&after.state()));
            seen.insert(after.state());
            let step = next(before.state(), a);
            match (&res, &step) {
                (Ok(to), Ok(t)) => {
                    assert_eq!(*to, t.to);
                    assert_eq!(after.state(), t.to);
                    if let Some(needs) = t.needs_pay {
                        assert_eq!(before.pay(), Some(needs), "seed {seed}: guard skipped");
                    }
                    let added = if a == Action::Place { 2 } else { 1 };
                    assert_eq!(r.shop.events(o).unwrap().len(), events + added);
                }
                (Ok(_), Err(_)) => panic!(
                    "seed {seed}: illegal {a:?} from {:?} accepted",
                    before.state()
                ),
                (Err(e), _) => {
                    assert_eq!(after, before, "seed {seed}: refusal {e} changed the order");
                    assert_eq!(r.shop.events(o).unwrap().len(), events);
                    if step.is_err() {
                        assert!(matches!(e, CommerceError::Illegal { .. }), "{e}");
                    }
                }
            }
        }
    }
    assert_eq!(seen.len(), STATES.len(), "loop reached {seen:?}");
}

#[test]
fn transitions_table_is_deterministic_and_closed() {
    for t in TRANSITIONS {
        let dup = TRANSITIONS
            .iter()
            .filter(|x| x.from == t.from && x.action == t.action)
            .count();
        assert_eq!(dup, 1, "{t:?}");
    }
    for &s in &[State::Fulfilled, State::Cancelled, State::Refunded] {
        for &a in ACTIONS {
            assert!(next(s, a).is_err(), "{s:?} is terminal");
        }
    }
}
