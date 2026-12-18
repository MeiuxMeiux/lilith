//! Bounded full-page cache keyed by (path, skin id) with tag invalidation.
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
};

type Key = (String, String);

#[derive(Debug)]
struct Entry {
    html: Arc<str>,
    tags: Vec<String>,
}

#[derive(Default, Debug)]
struct Inner {
    map: HashMap<Key, Entry>,
    order: VecDeque<Key>,
}

#[derive(Debug)]
pub struct PageCache {
    cap: usize,
    inner: Mutex<Inner>,
}

impl PageCache {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            inner: Mutex::default(),
        }
    }

    pub fn get(&self, path: &str, skin: &str) -> Option<Arc<str>> {
        let g = self.inner.lock().ok()?;
        g.map
            .get(&(path.to_string(), skin.to_string()))
            .map(|e| e.html.clone())
    }

    pub fn put(&self, path: &str, skin: &str, html: Arc<str>, tags: Vec<String>) {
        let Ok(mut g) = self.inner.lock() else { return };
        let key = (path.to_string(), skin.to_string());
        if g.map.insert(key.clone(), Entry { html, tags }).is_none() {
            g.order.push_back(key);
        }
        while g.map.len() > self.cap {
            match g.order.pop_front() {
                Some(old) => {
                    g.map.remove(&old);
                }
                None => break,
            }
        }
    }

    /// Evict every page that depends on any of `tags`; returns how many went.
    pub fn publish(&self, tags: &[&str]) -> usize {
        let Ok(mut g) = self.inner.lock() else {
            return 0;
        };
        let before = g.map.len();
        g.map
            .retain(|_, e| !e.tags.iter().any(|t| tags.contains(&t.as_str())));
        let Inner { map, order } = &mut *g;
        order.retain(|k| map.contains_key(k));
        before - g.map.len()
    }

    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.map.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
