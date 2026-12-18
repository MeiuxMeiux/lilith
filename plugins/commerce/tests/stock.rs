//! Stock ledger: concurrent reserves never oversell, expiry returns stock, levels derive.

mod common;

use std::sync::{Arc, Barrier};

use common::{rig, tee, TTL};
use lilith_plugin_commerce::{CommerceError, Level};

#[test]
fn concurrent_reserves_never_oversell() {
    let r = rig();
    let (_, v) = tee(&r, 25);
    let threads = 16;
    let gate = Arc::new(Barrier::new(threads));
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let (shop, gate) = (r.shop.clone(), gate.clone());
            std::thread::spawn(move || {
                gate.wait();
                (0..4).filter(|_| shop.reserve(v, 1).is_ok()).count()
            })
        })
        .collect();
    let won: usize = handles.into_iter().map(|h| h.join().unwrap()).sum();
    assert_eq!(won, 25, "exactly the stock on hand is reservable");
    let l = r.shop.level(v).unwrap();
    assert_eq!(
        l,
        Level {
            on_hand: 25,
            reserved: 25,
            available: 0
        }
    );
    assert!(matches!(
        r.shop.reserve(v, 1),
        Err(CommerceError::Insufficient { available: 0, .. })
    ));
}

#[test]
fn expired_reservation_returns_stock() {
    let r = rig();
    let (_, v) = tee(&r, 3);
    let res = r.shop.reserve(v, 3).unwrap();
    assert_eq!(r.shop.level(v).unwrap().available, 0);
    r.advance(TTL);
    assert_eq!(
        r.shop.level(v).unwrap(),
        Level {
            on_hand: 3,
            reserved: 0,
            available: 3
        }
    );
    assert!(matches!(
        r.shop.commit(res),
        Err(CommerceError::Closed { .. })
    ));
    let status = r.store.read(|t| {
        t.one::<(String,)>(
            "SELECT status FROM commerce_reservations WHERE id = ?1",
            [res],
        )
    });
    assert_eq!(status.unwrap().0, "expired");
}

#[test]
fn commit_release_and_adjust_derive_levels() {
    let r = rig();
    let (_, v) = tee(&r, 10);
    let a = r.shop.reserve(v, 4).unwrap();
    let b = r.shop.reserve(v, 2).unwrap();
    r.shop.commit(a).unwrap();
    r.shop.release(b).unwrap();
    assert_eq!(
        r.shop.level(v).unwrap(),
        Level {
            on_hand: 6,
            reserved: 0,
            available: 6
        }
    );
    assert!(r.shop.release(b).is_err(), "a reservation closes once");
    r.shop.adjust(v, -1, "damaged in transit").unwrap();
    assert!(matches!(
        r.shop.adjust(v, -6, "recount"),
        Err(CommerceError::Insufficient { .. })
    ));
    assert!(r.shop.adjust(v, 1, " ").is_err(), "adjust needs a reason");
    assert_eq!(r.shop.level(v).unwrap().available, 5);
}

#[test]
fn moves_are_append_only() {
    let r = rig();
    let (_, v) = tee(&r, 2);
    let upd = r
        .store
        .write(|t| t.execute("UPDATE commerce_stock_moves SET qty = 99", []));
    assert!(upd.is_err());
    let del = r
        .store
        .write(|t| t.execute("DELETE FROM commerce_stock_moves WHERE qty > 0", []));
    assert!(del.is_err());
    assert_eq!(r.shop.level(v).unwrap().on_hand, 2);
}
