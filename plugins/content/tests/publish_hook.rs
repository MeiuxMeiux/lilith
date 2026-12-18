//! W4-05d: the optional publish observer hears every id that went live (publish now and
//! each `publish_due` id), only after commit, never on a refused publish, and a
//! panicking observer never fails the publish. No observer = today's behaviour.

mod common;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_content::tree::Observer;
use lilith_plugin_content::{Kind, Status, Tree};

type Seen = Arc<Mutex<Vec<String>>>;

fn observed(now: Arc<AtomicI64>) -> (Tree, Seen) {
    let seen: Seen = Arc::default();
    let s = seen.clone();
    let obs: Observer = Arc::new(move |ids: &[String]| s.lock().unwrap().extend_from_slice(ids));
    let clock = Arc::new(move || now.load(Ordering::SeqCst));
    (Tree::new(common::store(), clock).with_observer(obs), seen)
}

#[test]
fn publish_now_tells_the_observer_once_after_commit() {
    let (tree, seen) = observed(Arc::new(AtomicI64::new(1_000)));
    let n = tree.create(None, Kind::Page, "about", "About").unwrap();
    assert!(seen.lock().unwrap().is_empty(), "create is not a publish");
    tree.publish(&n.id).unwrap();
    assert_eq!(*seen.lock().unwrap(), vec![n.id.clone()]);
    assert!(
        tree.publish(&n.id).is_err(),
        "published -> published is refused"
    );
    assert_eq!(seen.lock().unwrap().len(), 1, "a refused publish is silent");
}

#[test]
fn publish_due_tells_the_observer_each_id_exactly_once() {
    let now = Arc::new(AtomicI64::new(1_000));
    let (tree, seen) = observed(now.clone());
    let a = tree.create(None, Kind::Page, "a", "A").unwrap();
    let b = tree.create(None, Kind::Page, "b", "B").unwrap();
    tree.schedule(&a.id, 2_000).unwrap();
    tree.schedule(&b.id, 3_000).unwrap();
    assert!(tree.publish_due().unwrap().is_empty());
    assert!(seen.lock().unwrap().is_empty(), "nothing due = no call");
    now.store(5_000, Ordering::SeqCst);
    assert_eq!(
        tree.publish_due().unwrap(),
        vec![a.id.clone(), b.id.clone()]
    );
    assert!(tree.publish_due().unwrap().is_empty());
    assert_eq!(*seen.lock().unwrap(), vec![a.id, b.id]);
}

#[test]
fn a_panicking_observer_never_fails_the_publish() {
    let obs: Observer = Arc::new(|_: &[String]| panic!("observer down"));
    let tree = Tree::new(common::store(), Arc::new(|| 1_000)).with_observer(obs);
    let n = tree.create(None, Kind::Page, "about", "About").unwrap();
    let got = tree.publish(&n.id).unwrap();
    assert_eq!(got.status, Status::Published);
}

#[test]
fn no_observer_is_todays_behaviour() {
    let tree = Tree::new(common::store(), Arc::new(|| 1_000));
    let n = tree.create(None, Kind::Page, "about", "About").unwrap();
    assert_eq!(tree.publish(&n.id).unwrap().status, Status::Published);
}
