//! Two holds and a new run for the same hours at the same moment: exactly one wins.
#![cfg(all(feature = "runs", feature = "intake"))]

use std::sync::{Arc, Barrier};

use super::one_bus::intake_kit::HOUR;
use super::one_bus::{ask, bus, date, newest, run, DAY};
use lilith_plugin_intake::request::{ReqAction, ReqMove};
use lilith_plugin_intake::Intake;
use lilithd::wire::{intake, one_bus};

#[tokio::test(flavor = "multi_thread")]
async fn two_writes_at_the_same_moment_have_one_winner() {
    let (r, _, svc, d) = bus(0).await;
    let st = r.booted.state.store.clone();
    let s2 = st.clone();
    let it = Intake::new(st, Arc::new(move || intake::settings(&s2)))
        .with_shared(Arc::new(one_bus::run_on));
    let mv = ReqMove {
        actor: "owner",
        ..ReqMove::default()
    };
    for n in 0..4 {
        // four rounds stay under the public form limit
        let day = d + n * DAY;
        assert_eq!(ask(&r, day + 8 * HOUR, day + 12 * HOUR).await.0, 202);
        let a = newest(&r);
        assert_eq!(ask(&r, day + 9 * HOUR, day + 13 * HOUR).await.0, 202);
        let b = newest(&r);
        let when = date(&r, day);
        let gate = Barrier::new(3);
        let held = |id: &str| {
            gate.wait();
            it.act_request(id, ReqAction::Hold, &mv).is_ok()
        };
        let wins = std::thread::scope(|s| {
            let x = s.spawn(|| held(&a));
            let y = s.spawn(|| held(&b));
            let z = s.spawn(|| {
                gate.wait();
                run(&svc, &when, 10 * 60).is_ok()
            });
            [x, y, z]
                .map(|h| h.join().unwrap() as u8)
                .iter()
                .sum::<u8>()
        });
        assert_eq!(wins, 1, "round {n}");
    }
}
