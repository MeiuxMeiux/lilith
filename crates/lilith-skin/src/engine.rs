//! The engine: default skin, optional product overrides, atomic active-skin swap.
use crate::{compile::Compiled, pack::Pack, Fallback, FontCatalog, SkinError};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, RwLock},
};

struct State {
    active: Arc<Compiled>,
    previous: Option<Arc<Compiled>>,
}

pub struct Engine {
    default: Pack,
    product: BTreeMap<String, String>,
    fonts: FontCatalog,
    state: RwLock<State>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("active", &self.active_id())
            .finish()
    }
}

impl Engine {
    /// The default pack must itself be valid; it is the fallback of last resort.
    pub fn new(
        default: Pack,
        product: BTreeMap<String, String>,
        fonts: FontCatalog,
    ) -> Result<Self, SkinError> {
        let active = Arc::new(Compiled::build(&default, &default, &product)?);
        Ok(Self {
            default,
            product,
            fonts,
            state: RwLock::new(State {
                active,
                previous: None,
            }),
        })
    }

    /// The active skin's stylesheet (its tokens.css).
    pub fn active_css(&self) -> String {
        self.state
            .read()
            .map(|s| s.active.css.clone())
            .unwrap_or_default()
    }

    pub fn active_id(&self) -> String {
        self.state
            .read()
            .map(|s| s.active.id.clone())
            .unwrap_or_default()
    }

    fn swap(&self, next: Arc<Compiled>) {
        if let Ok(mut s) = self.state.write() {
            let old = std::mem::replace(&mut s.active, next);
            s.previous = Some(old);
        }
    }

    /// Activate the pack in `dir`. A broken pack activates the default and says why.
    pub fn activate_dir(&self, dir: &Path) -> Option<Fallback> {
        let label = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("?")
            .to_string();
        let built = Pack::load(dir, &self.fonts)
            .and_then(|p| Compiled::build(&self.default, &p, &self.product));
        match built {
            Ok(c) => {
                self.swap(Arc::new(c));
                None
            }
            Err(reason) => {
                if let Ok(d) = Compiled::build(&self.default, &self.default, &self.product) {
                    self.swap(Arc::new(d));
                }
                Some(Fallback {
                    skin: label,
                    reason,
                })
            }
        }
    }

    /// Swap back to the previous skin; false when there is none.
    pub fn revert(&self) -> bool {
        let Ok(mut s) = self.state.write() else {
            return false;
        };
        match s.previous.take() {
            Some(prev) => {
                s.previous = Some(std::mem::replace(&mut s.active, prev));
                true
            }
            None => false,
        }
    }

    pub fn render(&self, template: &str, ctx: impl Serialize) -> Result<String, SkinError> {
        let active = self
            .state
            .read()
            .map(|s| s.active.clone())
            .map_err(|_| SkinError::Io("poisoned".into()))?;
        active.render(template, ctx)
    }
}
