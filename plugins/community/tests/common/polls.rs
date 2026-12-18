//! Polls rig: comments over the shared in-memory store, the real kernel K1-09 `Pow`
//! (8 bits, on its own manual clock) as the PoW port, roomy member limits and a tight
//! guest limit (3 a minute) so the rate-limit test is short.

use std::sync::Arc;

use lilith_kernel::limits::{solve, ManualClock, Pow, Salt};
use lilith_plugin_community::comments::Limiter;
use lilith_plugin_community::polls::{GuestBallot, NewPoll, Visibility, Voters};
use lilith_plugin_community::{Comments, Polls};

use lilith_store::Store;

use super::{rig_on, store, Manual, ADA, BO};

pub const HOUR: i64 = 3_600_000;

pub struct PollRig {
    pub p: Polls,
    pub c: Comments,
    pub clock: Manual,
    pub pow: Pow,
    pub store: Store,
}

/// Polls over `c` with the kernel PoW verifier wired as the port.
pub fn polls_over(c: &Comments, clock: &Manual) -> (Polls, Pow) {
    let pow = Pow::new(
        Salt::from_bytes([7; 32]),
        Arc::new(ManualClock::at(1_000)),
        8,
        600_000,
        1_000,
    );
    let v = pow.clone();
    let port = Arc::new(move |ch: &str, s: &str| v.verify(ch, s).is_ok());
    let k = clock.clone();
    let now: lilith_plugin_community::comments::Clock = Arc::new(move || k.now());
    let p = Polls::new(c.clone(), port).with_limiters(
        Limiter::new(100_000, 60_000, now.clone()),
        Limiter::new(3, 60_000, now),
    );
    (p, pow)
}

pub fn prig(name: &str) -> PollRig {
    let s = store(name);
    let (c, clock) = rig_on(s.clone(), &[ADA, BO]);
    let (p, pow) = polls_over(&c, &clock);
    PollRig {
        p,
        c,
        clock,
        pow,
        store: s,
    }
}

/// A single-choice member poll on `docs`, open an hour, results always shown.
pub fn spec(clock: &Manual) -> NewPoll {
    NewPoll {
        node: "docs".into(),
        question: "Which Nocturne theme?".into(),
        options: vec!["Dusk".into(), "Midnight".into(), "Dawn".into()],
        max_picks: 1,
        closes_at: Some(clock.now() + HOUR),
        visibility: Visibility::Always,
        voters: Voters::Member,
        allow_change: false,
    }
}

/// A guest ballot with a freshly solved challenge from `pow`.
pub fn solved(pow: &Pow, guest: &str, client: &str) -> GuestBallot {
    let challenge = pow.issue();
    GuestBallot {
        guest_id: guest.into(),
        client: client.into(),
        solution: solve(&challenge).unwrap(),
        challenge,
        honeypot: String::new(),
    }
}

/// Knock one cached count off by +5 behind the plugin's back (drift for recount).
pub fn corrupt(r: &PollRig, poll: &str) {
    r.store
        .write(|c| {
            c.execute(
                "UPDATE community_poll_counts SET n = n + 5 WHERE poll_id = ?1 AND option = 1",
                [poll],
            )?;
            Ok(())
        })
        .unwrap();
}

impl PollRig {
    /// The same (already spent) challenge and solution under another guest id.
    pub fn replay(b: &GuestBallot, guest: &str) -> GuestBallot {
        GuestBallot {
            guest_id: guest.into(),
            client: "c-replay".into(),
            ..b.clone()
        }
    }
}
