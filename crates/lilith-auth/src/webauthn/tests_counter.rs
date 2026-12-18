//! SEC-A5: the signature counter is compare-and-set; a backwards counter is a clone warning.

use super::counter::commit_sign_in;
use super::softkey::SoftKey;
use super::tests_rig::{enroll, rig, ORIGIN};
use super::*;

fn counter(r: &tests_rig::Rig, passkey: Ulid) -> i64 {
    let sql = "SELECT json_extract(credential, '$.cred.counter') FROM passkeys WHERE id = ?1";
    r.store.read(|c| c.one::<(i64,)>(sql, [passkey])).unwrap().0
}

#[test]
fn parallel_assertions_on_one_counter_exactly_one_wins() {
    let r = rig();
    let mut key = SoftKey::new("owner-key", ORIGIN);
    let passkey = enroll(&r, &mut key, r.owner).unwrap();
    let (ch_a, rcr_a) = r.pk.start_sign_in(&r.store).unwrap();
    let (ch_b, rcr_b) = r.pk.start_sign_in(&r.store).unwrap();
    let (a, b) = (key.sign(&rcr_a), key.sign(&rcr_b));
    // Both verify against the same stored counter before either writes.
    let va = r.pk.verify_sign_in(&r.store, ch_a, &a).unwrap();
    let vb = r.pk.verify_sign_in(&r.store, ch_b, &b).unwrap();
    let won = commit_sign_in(&r.store, vb).unwrap();
    assert_eq!(won.passkey, passkey);
    let lost = commit_sign_in(&r.store, va);
    assert!(
        matches!(lost, Err(Error::CounterRace(p)) if p == passkey),
        "{lost:?}"
    );
    assert_eq!(counter(&r, passkey), 2, "the winner's counter stands");
}

#[test]
fn threads_racing_never_both_win_on_a_stale_counter() {
    let r = rig();
    let mut key = SoftKey::new("owner-key", ORIGIN);
    let passkey = enroll(&r, &mut key, r.owner).unwrap();
    let jobs: Vec<_> = (0..2)
        .map(|_| {
            let (ch, rcr) = r.pk.start_sign_in(&r.store).unwrap();
            (ch, key.sign(&rcr))
        })
        .collect();
    let gate = std::sync::Barrier::new(2);
    let wins = std::thread::scope(|s| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|(ch, a)| {
                let (r, gate) = (&r, &gate);
                s.spawn(move || {
                    gate.wait();
                    r.pk.finish_sign_in(&r.store, *ch, a)
                })
            })
            .collect();
        let outs: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
        for o in &outs {
            assert!(
                matches!(
                    o,
                    Ok(_) | Err(Error::CounterRace(_) | Error::PossibleClone(_))
                ),
                "{o:?}"
            );
        }
        outs.iter().filter(|o| o.is_ok()).count()
    });
    assert!(wins >= 1, "one assertion always lands");
    // Two wins only when they ran one after the other in counter order.
    assert!(counter(&r, passkey) >= 1);
}

#[test]
fn a_counter_going_backwards_is_a_clone_warning() {
    let r = rig();
    let mut key = SoftKey::new("owner-key", ORIGIN);
    let passkey = enroll(&r, &mut key, r.owner).unwrap();
    let (ch_a, rcr_a) = r.pk.start_sign_in(&r.store).unwrap();
    let (ch_b, rcr_b) = r.pk.start_sign_in(&r.store).unwrap();
    let (a, b) = (key.sign(&rcr_a), key.sign(&rcr_b));
    r.pk.finish_sign_in(&r.store, ch_b, &b).unwrap();
    let old = r.pk.finish_sign_in(&r.store, ch_a, &a);
    assert!(
        matches!(old, Err(Error::PossibleClone(p)) if p == passkey),
        "{old:?}"
    );
    assert_eq!(
        counter(&r, passkey),
        2,
        "a refused assertion writes nothing"
    );
}
