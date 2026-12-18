//! Off the hot path: the serve layer offers each [`Hit`] to a bounded channel and moves
//! on (a full channel drops the hit; counts are best-effort, pages never wait). One
//! worker thread owns the in-memory [`Uniques`] and writes the aggregates.

use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

use crate::classify::Hit;
use crate::tally::Tally;
use crate::uniques::Uniques;

/// Hits waiting before new ones are dropped.
pub const QUEUE: usize = 1024;

/// The sending side the serve layer holds.
#[derive(Debug, Clone)]
pub struct Counter {
    tx: SyncSender<Hit>,
}

impl Counter {
    /// A counter and the receiving end (the worker's, or a test's).
    pub fn channel(cap: usize) -> (Self, Receiver<Hit>) {
        let (tx, rx) = sync_channel(cap);
        (Self { tx }, rx)
    }

    /// A counter with its worker thread writing through `tally`.
    pub fn spawn(tally: Tally) -> std::io::Result<Self> {
        let (me, rx) = Self::channel(QUEUE);
        std::thread::Builder::new()
            .name("visits".into())
            .spawn(move || work(&tally, &rx))?;
        Ok(me)
    }

    /// Queue one hit; `false` when it was dropped (queue full or worker gone).
    pub fn offer(&self, hit: Hit) -> bool {
        self.tx.try_send(hit).is_ok()
    }
}

/// Drain `rx` until every sender is gone.
pub fn work(tally: &Tally, rx: &Receiver<Hit>) {
    let mut uniques = Uniques::default();
    while let Ok(hit) = rx.recv() {
        let _ = step(tally, &mut uniques, &hit); // a failed write loses one count only
    }
}

/// Count one hit today: a new day sweeps old days (retention) and starts a fresh
/// uniques set; hits past a client's per-page cap are dropped; anonymous hits are capped
/// the same way but never touch the uniques set.
pub fn step(tally: &Tally, uniques: &mut Uniques, hit: &Hit) -> lilith_store::Result<()> {
    let day = tally.today();
    if uniques.day() != Some(day) {
        tally.sweep()?;
    }
    // One client reloading one page stops moving its views past the cap.
    if !uniques.admit(day, &hit.ip, &hit.ua, &hit.path) {
        return Ok(());
    }
    let n = match hit.anon {
        true => 0,
        false => uniques.see(day, &hit.ip, &hit.ua),
    };
    tally.record(day, hit, n)
}
