//! In-process typed events (card K1-04): broadcast to every live subscriber, no
//! persistence. Each subscriber gets a bounded queue; a full queue drops the event for
//! that subscriber (counted in [`Bus::dropped`]) so a slow reader never blocks
//! publishers. Anything that must survive a restart belongs in [`crate::jobs`].

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};

#[cfg(test)]
mod tests;

/// Default per-subscriber queue length.
pub const DEFAULT_CAPACITY: usize = 256;

/// A typed broadcast bus. Cheap to clone; clones share subscribers.
#[derive(Debug)]
pub struct Bus<E> {
    inner: Arc<Inner<E>>,
}

#[derive(Debug)]
struct Inner<E> {
    subs: Mutex<Vec<SyncSender<E>>>,
    capacity: usize,
    dropped: AtomicU64,
}

impl<E> Clone for Bus<E> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<E: Clone + Send + 'static> Default for Bus<E> {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_CAPACITY)
    }
}

impl<E: Clone + Send + 'static> Bus<E> {
    /// A bus whose subscribers each buffer at most `capacity` events (minimum 1).
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: Arc::new(Inner {
                subs: Mutex::new(Vec::new()),
                capacity: capacity.max(1),
                dropped: AtomicU64::new(0),
            }),
        }
    }

    /// A new subscriber; it sees events published from now on. Drop it to unsubscribe.
    pub fn subscribe(&self) -> Receiver<E> {
        let (tx, rx) = sync_channel(self.inner.capacity);
        self.lock().push(tx);
        rx
    }

    /// Send `event` to every live subscriber; returns how many received it.
    pub fn publish(&self, event: &E) -> usize {
        let mut subs = self.lock();
        let mut delivered = 0;
        subs.retain(|tx| match tx.try_send(event.clone()) {
            Ok(()) => {
                delivered += 1;
                true
            }
            Err(TrySendError::Full(_)) => {
                self.inner.dropped.fetch_add(1, Ordering::Relaxed);
                true
            }
            Err(TrySendError::Disconnected(_)) => false,
        });
        delivered
    }

    /// Live subscribers (as of the last publish; dropped receivers are pruned there).
    pub fn subscribers(&self) -> usize {
        self.lock().len()
    }

    /// Events dropped because a subscriber's queue was full.
    pub fn dropped(&self) -> u64 {
        self.inner.dropped.load(Ordering::Relaxed)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<SyncSender<E>>> {
        self.inner
            .subs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
