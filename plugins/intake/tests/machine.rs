//! Inquiry machine: a seeded property loop. Every random action sequence leaves a legal
//! status, every accepted step is in TRANSITIONS, every refusal changes nothing (and an
//! illegal one is typed), and every accepted change appends exactly one event row.

mod common;

use common::{book, local, policy, request, rig, DAY, SETTINGS};
use lilith_plugin_intake::{next, Action, IntakeError, Status, ACTIONS, STATUSES, TRANSITIONS};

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

#[test]
fn random_action_sequences_stay_legal() {
    let r = rig();
    // Room for every booking the walk makes: no blocked dates, no day cap in the way.
    r.save(
        &SETTINGS
            .replace(r#""max_per_day":2"#, r#""max_per_day":48"#)
            .replace("2026-11-26", ""),
    );
    let mut seen = std::collections::HashSet::new();
    // Each booking needs its own free slot: walk Mon-Fri 09:00-15:00 (EST; +1h in EDT).
    let mut slots = (0..60).flat_map(|w| (0..5).flat_map(move |d| (9..15).map(move |h| (w, d, h))));
    let mut slot = move || {
        let (w, d, h) = slots.next().unwrap();
        local(2026, 11, 23, h, 0) + (w * 7 + d) * DAY
    };
    for seed in 1..=150_u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let id = r.inquiry();
        for _ in 0..12 {
            let before = r.intake.inquiry(id).unwrap();
            let events = r.intake.events(id).unwrap().len();
            let a = ACTIONS[rng.pick(ACTIONS.len())];
            let res = match a {
                Action::Quote => r
                    .intake
                    .quote(id, &book(), &policy(), &request(), 80 * DAY)
                    .map(|_| Status::Quoted),
                Action::Book => r.intake.book(id, slot()).map(|_| Status::Booked),
                _ => r.intake.act(id, a),
            };
            let after = r.intake.inquiry(id).unwrap();
            assert!(STATUSES.contains(&after.status));
            seen.insert(after.status);
            match (&res, next(before.status, a)) {
                (Ok(to), Ok(t)) => {
                    assert_eq!((*to, after.status), (t.to, t.to), "seed {seed}");
                    assert_eq!(r.intake.events(id).unwrap().len(), events + 1);
                }
                (Ok(_), Err(_)) => panic!("seed {seed}: illegal {a:?} from {:?}", before.status),
                (Err(e), step) => {
                    assert_eq!(after, before, "seed {seed}: refusal {e} changed it");
                    assert_eq!(r.intake.events(id).unwrap().len(), events);
                    if step.is_err() {
                        assert!(matches!(e, IntakeError::Illegal { .. }), "{e}");
                    } else {
                        panic!(
                            "seed {seed}: legal {a:?} from {:?} refused: {e}",
                            before.status
                        );
                    }
                }
            }
        }
    }
    assert_eq!(seen.len(), STATUSES.len(), "loop reached {seen:?}");
}

#[test]
fn transitions_table_is_deterministic_and_closed_is_terminal() {
    for t in TRANSITIONS {
        let dup = TRANSITIONS
            .iter()
            .filter(|x| x.from == t.from && x.action == t.action)
            .count();
        assert_eq!(dup, 1, "{t:?}");
    }
    for &a in ACTIONS {
        assert!(next(Status::Closed, a).is_err(), "closed is terminal");
    }
}

#[test]
fn illegal_transition_is_typed() {
    let r = rig();
    let id = r.inquiry();
    r.intake.act(id, Action::Close).unwrap();
    let e = r.intake.act(id, Action::Restore).unwrap_err();
    assert!(
        matches!(
            e,
            IntakeError::Illegal {
                from: "closed",
                action: "restore"
            }
        ),
        "{e}"
    );
    let e = r
        .intake
        .quote(id, &book(), &policy(), &request(), DAY)
        .unwrap_err();
    assert!(
        matches!(
            e,
            IntakeError::Illegal {
                from: "closed",
                action: "quote"
            }
        ),
        "{e}"
    );
}
