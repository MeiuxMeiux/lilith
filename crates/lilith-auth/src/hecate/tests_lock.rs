//! BETA-SEC-A3: the passphrase lock under concurrency, and the escalating repeat lock.

use super::passphrase::MAX_DOUBLINGS;
use super::tests_rig::{rig, Rig, PHRASE};
use super::*;
use crate::webauthn::Clock;

const WRONG: &str = "wrong wrong wrong";

fn state(r: &Rig) -> (i64, Option<i64>) {
    let sql = "SELECT fails, locked_until_ms FROM passphrases WHERE user_id = ?1";
    r.store.read(|c| c.one(sql, [r.owner])).unwrap()
}

#[test]
fn concurrent_guesses_never_pass_max_fails() {
    let r = rig(Policy::default());
    r.pass.set(&r.store, &r.session(true), PHRASE).unwrap();
    let (threads, per) = (2, 8);
    let results: Vec<Error> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    (0..per)
                        .map(|_| r.pass.verify(&r.store, r.owner, WRONG).unwrap_err())
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let bad = results
        .iter()
        .filter(|e| matches!(e, Error::BadPassphrase))
        .count();
    let locked = results
        .iter()
        .filter(|e| matches!(e, Error::Locked))
        .count();
    let max = Policy::default().max_fails as usize;
    assert_eq!(
        bad, max,
        "exactly max_fails guesses evaluated before the lock"
    );
    assert_eq!(bad + locked, threads * per);
    let lock_ms = Policy::default().lock_ms;
    assert_eq!(state(&r), (max as i64, Some(tests_rig::T0 + lock_ms)));
    assert!(matches!(
        r.pass.verify(&r.store, r.owner, PHRASE),
        Err(Error::Locked)
    ));
}

#[test]
fn repeat_locks_escalate_and_a_match_clears() {
    let policy = Policy {
        max_fails: 2,
        lock_ms: 1000,
        ..Policy::default()
    };
    let r = rig(policy);
    r.pass.set(&r.store, &r.session(true), PHRASE).unwrap();
    let round = |k: i64| {
        for _ in 0..2 {
            assert!(matches!(
                r.pass.verify(&r.store, r.owner, WRONG),
                Err(Error::BadPassphrase)
            ));
        }
        let now = r.clock.now_ms();
        let (fails, until) = state(&r);
        assert_eq!(fails, 2 * k, "fails are not reset at a lock");
        let want = 1000 << (k - 1).min(MAX_DOUBLINGS);
        assert_eq!(until, Some(now + want), "lock {k}");
        assert!(matches!(
            r.pass.verify(&r.store, r.owner, PHRASE),
            Err(Error::Locked)
        ));
        r.clock.advance(want + 1);
    };
    for k in 1..=MAX_DOUBLINGS + 2 {
        round(k);
    }
    r.pass.verify(&r.store, r.owner, PHRASE).unwrap();
    assert_eq!(state(&r), (0, None));
    round(1);
}
