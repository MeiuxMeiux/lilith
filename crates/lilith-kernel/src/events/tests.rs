use super::*;

#[derive(Debug, Clone, PartialEq)]
enum Ev {
    Published(u32),
}

#[test]
fn every_subscriber_gets_each_event() {
    let bus = Bus::<Ev>::default();
    let a = bus.subscribe();
    let b = bus.subscribe();
    assert_eq!(bus.publish(&Ev::Published(1)), 2);
    assert_eq!(a.try_recv().unwrap(), Ev::Published(1));
    assert_eq!(b.try_recv().unwrap(), Ev::Published(1));
}

#[test]
fn late_subscriber_misses_earlier_events() {
    let bus = Bus::<Ev>::default();
    bus.publish(&Ev::Published(1));
    let late = bus.subscribe();
    assert!(late.try_recv().is_err());
}

#[test]
fn dropped_receiver_is_pruned() {
    let bus = Bus::<Ev>::default();
    let a = bus.subscribe();
    drop(bus.subscribe());
    assert_eq!(bus.publish(&Ev::Published(2)), 1);
    assert_eq!(bus.subscribers(), 1);
    drop(a);
}

#[test]
fn full_queue_drops_instead_of_blocking() {
    let bus = Bus::<Ev>::with_capacity(1);
    let rx = bus.subscribe();
    assert_eq!(bus.publish(&Ev::Published(1)), 1);
    assert_eq!(bus.publish(&Ev::Published(2)), 0);
    assert_eq!(bus.dropped(), 1);
    assert_eq!(rx.try_recv().unwrap(), Ev::Published(1));
}

#[test]
fn clones_share_subscribers_across_threads() {
    let bus = Bus::<Ev>::default();
    let rx = bus.subscribe();
    let b2 = bus.clone();
    std::thread::spawn(move || b2.publish(&Ev::Published(7)))
        .join()
        .unwrap();
    assert_eq!(rx.recv().unwrap(), Ev::Published(7));
}
