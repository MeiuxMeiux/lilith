//! Review G2: junk, unknown and wrong-secret tokens are refused from a read, without
//! waiting for the writer; a good token still verifies (and writes) as before.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::tests_rig::rig;
use super::*;

#[test]
fn bad_tokens_never_wait_for_the_writer() {
    let r = rig();
    let m = r.mint(&[Scope::ContentView]);
    let (head, last) = m.token.split_at(m.token.len() - 1);
    let wrong = format!("{head}{}", if last == "a" { "b" } else { "a" });
    let unknown = format!("lat_{}_{}", "0".repeat(12), "a".repeat(64));
    let (held, hold) = (mpsc::channel::<()>(), mpsc::channel::<()>());
    let store = r.store.clone();
    let writer = std::thread::spawn(move || {
        store
            .write(|_c| {
                held.0.send(()).unwrap();
                let _ = hold.1.recv_timeout(Duration::from_secs(20));
                Ok(())
            })
            .unwrap();
    });
    held.1.recv().unwrap(); // the writer is now taken
    let t0 = Instant::now();
    for junk in ["", "lat_", "Bearer x", unknown.as_str(), wrong.as_str()] {
        let got = r.verify(junk, Scope::ContentView);
        assert!(matches!(got, Err(Error::Invalid)), "{junk:?}: {got:?}");
    }
    assert!(
        t0.elapsed() < Duration::from_secs(10),
        "a bad token waited for the writer"
    );
    hold.0.send(()).unwrap();
    writer.join().unwrap();
    let p = r.verify(&m.token, Scope::ContentView).unwrap();
    assert_eq!(p.token, m.id);
}
