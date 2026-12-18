//! Replay guard store: event ids already handled.
use std::collections::{BTreeSet, VecDeque};
use std::sync::Mutex;

/// Event ids already handled. `remember` after the event is applied or ignored.
pub trait Seen: Send + Sync + std::fmt::Debug {
    fn seen(&self, event_id: &str) -> bool;
    fn remember(&self, event_id: &str);
}

/// In-memory, bounded (oldest forgotten first); Stripe's tolerance window bounds replays.
#[derive(Debug, Default)]
pub struct MemSeen(Mutex<(BTreeSet<String>, VecDeque<String>)>);

const SEEN_CAP: usize = 4096;

impl Seen for MemSeen {
    fn seen(&self, id: &str) -> bool {
        self.0.lock().map(|g| g.0.contains(id)).unwrap_or(true)
    }
    fn remember(&self, id: &str) {
        if let Ok(mut g) = self.0.lock() {
            if g.0.insert(id.to_owned()) {
                g.1.push_back(id.to_owned());
            }
            while g.1.len() > SEEN_CAP {
                let old = g.1.pop_front().unwrap_or_default();
                g.0.remove(&old);
            }
        }
    }
}
