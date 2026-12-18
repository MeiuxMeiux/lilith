//! Scheduled publish through the real K1-04 queue and worker with an injected clock:
//! the `content.publish` job fires a scheduled node once its time comes, exactly once.
//! Content tables are in memory; the kernel jobs table needs its own temp file.

mod common;

use std::sync::Arc;

use lilith_kernel::jobs::{self, Clock as _, ManualClock, Queue, QueueConfig, Worker};
use lilith_plugin_content::{tree::tick_key, Content, Kind, Status, Tree, PUBLISH_JOB};
use lilith_sdk::Plugin;
use lilith_store::Store;

const START: u64 = 1_700_000_000_000;

struct Rig {
    tree: Tree,
    queue: Queue,
    worker: Worker,
    clock: ManualClock,
    _dir: tempfile::TempDir,
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("jobs.sqlite3");
    jobs::migrate(&db).unwrap();
    let clock = ManualClock::at(START);
    let queue = Queue::new(
        Store::open(&db).unwrap(),
        Arc::new(clock.clone()),
        QueueConfig::default(),
    );
    let c = clock.clone();
    let now = Arc::new(move || i64::try_from(c.now_ms()).unwrap());
    let tree = Tree::new(common::store(), now);
    let plugin = Content::new(tree.clone());
    let handler = plugin.jobs().remove(0);
    assert_eq!(handler.kind, PUBLISH_JOB);
    let worker = Worker::new(queue.clone()).on(PUBLISH_JOB, move |j| (handler.run)(&j.payload));
    Rig {
        tree,
        queue,
        worker,
        clock,
        _dir: dir,
    }
}

impl Rig {
    fn now(&self) -> i64 {
        i64::try_from(self.clock.now_ms()).unwrap()
    }
    /// The host tick: enqueue `content.publish` keyed per minute, then drain.
    fn tick(&self) -> (bool, usize) {
        let key = tick_key(self.now());
        let e = self.queue.enqueue(PUBLISH_JOB, "", Some(&key), 3).unwrap();
        (e.inserted, self.worker.drain().unwrap())
    }
}

#[test]
fn scheduled_publish_fires_via_jobs_exactly_once() {
    let r = rig();
    let post = r.tree.create(None, Kind::Post, "launch-notes", "").unwrap();
    let at = r.now() + 90_000;
    assert_eq!(
        r.tree.schedule(&post.id, at).unwrap().status,
        Status::Scheduled
    );

    assert_eq!(r.tick(), (true, 1), "job ran");
    assert_eq!(
        r.tree.get(&post.id).unwrap().status,
        Status::Scheduled,
        "not due yet"
    );

    r.clock.advance(120_000);
    assert_eq!(r.tick(), (true, 1));
    let n = r.tree.get(&post.id).unwrap();
    assert_eq!(
        (n.status, n.published_at),
        (Status::Published, Some(r.now()))
    );
    let fired_at = n.published_at;

    // Same minute: the idempotency key enqueues nothing. Later ticks change nothing.
    assert_eq!(r.tick(), (false, 0));
    r.clock.advance(60_000);
    assert_eq!(r.tick(), (true, 1));
    assert_eq!(
        r.tree.get(&post.id).unwrap().published_at,
        fired_at,
        "fired once"
    );
    assert!(r.tree.publish_due().unwrap().is_empty());
}

#[test]
fn archived_or_unscheduled_nodes_never_fire() {
    let r = rig();
    let a = r.tree.create(None, Kind::Post, "a", "").unwrap();
    let b = r.tree.create(None, Kind::Post, "b", "").unwrap();
    r.tree.schedule(&a.id, r.now() + 1_000).unwrap();
    r.tree.schedule(&b.id, r.now() + 1_000).unwrap();
    r.tree.archive(&a.id).unwrap();
    r.tree.to_draft(&b.id).unwrap();
    r.clock.advance(60_000);
    assert_eq!(r.tick(), (true, 1));
    assert_eq!(r.tree.get(&a.id).unwrap().status, Status::Archived);
    assert_eq!(r.tree.get(&b.id).unwrap().status, Status::Draft);
}

#[test]
fn status_transitions_are_typed_and_archive_keeps_the_row() {
    let r = rig();
    let p = r.tree.create(None, Kind::Page, "about", "").unwrap();
    r.tree.publish(&p.id).unwrap();
    let again = r.tree.publish(&p.id);
    assert!(matches!(
        again,
        Err(lilith_plugin_content::Error::Transition { .. })
    ));
    r.tree.archive(&p.id).unwrap();
    assert!(
        r.tree.schedule(&p.id, r.now()).is_err(),
        "archived cannot be scheduled"
    );
    // Archived keeps its row and slug; restore brings it back as a draft.
    assert!(r.tree.create(None, Kind::Page, "ABOUT", "").is_err());
    assert_eq!(r.tree.to_draft(&p.id).unwrap().status, Status::Draft);
}

#[test]
fn unwired_plugin_job_fails_cleanly() {
    let h = Content::default().jobs().remove(0);
    assert!((h.run)("").unwrap_err().contains("no tree"));
}
