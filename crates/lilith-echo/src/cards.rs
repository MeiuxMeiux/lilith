//! Card registry and PNG cache, both keyed by the content hash ([`CardInput::key`]).
//! A page render registers its inputs ([`EchoOg`], the site's `OgImage`); the first
//! `GET /p/echo/og/<hash>.png` renders, later ones are served from memory. Both maps
//! are bounded: at the cap the map is cleared (a miss re-renders the same bytes).

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use lilith_skin::render::{OgImage, Page};

use crate::card::{CardInput, Palette};
use crate::render::{RenderError, Renderer};

/// Entries kept per map before it is cleared.
pub const CAP: usize = 1024;
/// Route prefix the card URLs use (the plugin mounts at `/p/echo`).
pub const OG_PREFIX: &str = "/p/echo/og/";

/// Inputs and rendered PNGs by hash, plus a render counter (tests read it).
#[derive(Debug, Default)]
pub struct Cards {
    inputs: Mutex<HashMap<String, CardInput>>,
    pngs: Mutex<HashMap<String, Arc<Vec<u8>>>>,
    renders: AtomicUsize,
    renderer: Renderer,
}

fn bounded_insert<V>(m: &Mutex<HashMap<String, V>>, k: String, v: V) {
    let mut m = m.lock().unwrap_or_else(PoisonError::into_inner);
    if m.len() >= CAP && !m.contains_key(&k) {
        m.clear();
    }
    m.insert(k, v);
}

impl Cards {
    /// Remember `input`; returns its hash.
    pub fn register(&self, input: CardInput) -> String {
        let k = input.key();
        bounded_insert(&self.inputs, k.clone(), input);
        k
    }

    /// The registered inputs for `hash`, if any.
    pub fn input(&self, hash: &str) -> Option<CardInput> {
        let m = self.inputs.lock().unwrap_or_else(PoisonError::into_inner);
        m.get(hash).cloned()
    }

    /// The PNG for `hash`: cached bytes, else render once and cache. `Ok(None)` = unknown.
    pub fn png(&self, hash: &str) -> Result<Option<Arc<Vec<u8>>>, RenderError> {
        let hit = self.pngs.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(b) = hit.get(hash) {
            return Ok(Some(b.clone()));
        }
        drop(hit);
        let Some(input) = self.input(hash) else {
            return Ok(None);
        };
        let bytes = Arc::new(self.renderer.png(&input.svg())?);
        self.renders.fetch_add(1, Ordering::Relaxed);
        bounded_insert(&self.pngs, hash.to_string(), bytes.clone());
        Ok(Some(bytes))
    }

    /// How many renders ran (a cache hit does not count).
    pub fn renders(&self) -> usize {
        self.renders.load(Ordering::Relaxed)
    }
}

/// Whether the echo plugin is enabled right now (read live, never a boot snapshot).
pub type Live = Arc<dyn Fn() -> bool + Send + Sync>;

/// The site's [`OgImage`]: registers the page's card and returns its URL; `None`
/// while `live` says echo is off (`live: None` = always on).
#[derive(Clone)]
pub struct EchoOg {
    pub cards: Arc<Cards>,
    pub site: String,
    pub palette: Palette,
    pub live: Option<Live>,
}

impl std::fmt::Debug for EchoOg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EchoOg")
            .field("site", &self.site)
            .finish_non_exhaustive()
    }
}

impl OgImage for EchoOg {
    fn og_image(&self, page: &Page) -> Option<String> {
        if self.live.as_ref().is_some_and(|on| !on()) {
            return None;
        }
        let input = CardInput {
            title: page.title.clone(),
            site: self.site.clone(),
            byline: page.description.clone(),
            path: page.path.clone(),
            palette: self.palette.clone(),
        };
        Some(format!("{OG_PREFIX}{}.png", self.cards.register(input)))
    }
}
