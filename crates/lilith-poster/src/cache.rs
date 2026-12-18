//! The PNG cache, keyed by [`crate::key`] (template + size + slots). Bounded: at [`CAP`]
//! entries the map is cleared (a miss re-renders the same bytes).

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::{fill, key, slots_for, RenderError, Renderer, Size};

/// PNGs kept before the cache is cleared.
pub const CAP: usize = 256;

/// One renderer plus its cache and a render counter (tests read it).
#[derive(Debug)]
pub struct Posters {
    renderer: Renderer,
    pngs: Mutex<HashMap<String, Arc<Vec<u8>>>>,
    renders: AtomicUsize,
}

impl Posters {
    pub fn new(renderer: Renderer) -> Self {
        Self {
            renderer,
            pngs: Mutex::default(),
            renders: AtomicUsize::new(0),
        }
    }

    /// The poster for `content` in template `tpl` at `size`: `(hash, png)`, cached.
    pub fn png(
        &self,
        tpl: &str,
        size: Size,
        content: &BTreeMap<String, String>,
    ) -> Result<(String, Arc<Vec<u8>>), RenderError> {
        let slots = slots_for(size, content);
        let k = key(tpl, size.as_str(), &slots);
        if let Some(b) = self.lock().get(&k) {
            return Ok((k, b.clone()));
        }
        let bytes = Arc::new(self.renderer.png(&fill(tpl, &slots), size)?);
        self.renders.fetch_add(1, Ordering::Relaxed);
        let mut m = self.lock();
        if m.len() >= CAP {
            m.clear();
        }
        m.insert(k.clone(), bytes.clone());
        Ok((k, bytes))
    }

    /// How many renders ran (a cache hit does not count).
    pub fn renders(&self) -> usize {
        self.renders.load(Ordering::Relaxed)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<Vec<u8>>>> {
        self.pngs.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
