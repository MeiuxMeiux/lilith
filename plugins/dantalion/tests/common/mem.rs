//! An in-memory source for the worker tests.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_dantalion::source::window;
use lilith_plugin_dantalion::{Kind, PageReq, RawItem, Source};

/// An in-memory source that logs every request's `before` and can be changed live.
#[derive(Default)]
pub struct Mem {
    pub items: Mutex<Vec<RawItem>>,
    pub asked: Mutex<Vec<(Kind, Option<i64>)>>,
    pub calls: AtomicUsize,
    /// Panic on this call number (1-based); 0 = never.
    pub panic_at: AtomicUsize,
    pub fail: Mutex<Option<String>>,
    pub id: String,
}

impl Mem {
    pub fn new(id: &str, items: Vec<RawItem>) -> Arc<Self> {
        let m = Self {
            id: id.into(),
            ..Self::default()
        };
        *m.items.lock().unwrap() = items;
        Arc::new(m)
    }
}

impl Source for Mem {
    fn id(&self) -> &str {
        &self.id
    }
    fn page(&self, req: &PageReq<'_>) -> Result<Vec<RawItem>, String> {
        let n = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        assert!(
            n != self.panic_at.load(Ordering::SeqCst),
            "killed mid-backfill"
        );
        self.asked.lock().unwrap().push((req.kind, req.before));
        if let Some(e) = self.fail.lock().unwrap().clone() {
            return Err(e);
        }
        Ok(window(self.items.lock().unwrap().clone(), req))
    }
}
