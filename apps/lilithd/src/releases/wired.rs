//! Releases plugin wiring: the shelf over a store handle walled to `releases_` (P9), the
//! content-addressed artifact store under `<data>/releases/files`, and the publish inbox
//! `<data>/releases/inbox` (both made 0700 if missing; nothing is ever removed). Unlock
//! limits live in the plugin (per-client strikes on refused codes, hourly grant cap);
//! they key on the client the Anansi layer resolves.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lilith_plugin_releases::{LocalFiles, Releases, Shelf};
use lilith_sdk::Plugin;
use lilith_store::{PluginStore, Store};

/// Releases' table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "releases_";

/// `<data>/releases`.
pub fn root(data: &Path) -> PathBuf {
    data.join("releases")
}

/// The only folder publish reads from: `<data>/releases/inbox`.
pub fn inbox(data: &Path) -> PathBuf {
    root(data).join("inbox")
}

/// The shelf over `store`, walled to [`PREFIX`].
pub fn shelf(store: &Store) -> Shelf {
    // PREFIX is a valid constant identifier, so this cannot fail.
    let h = PluginStore::new(store.clone(), PREFIX).expect("releases prefix");
    Shelf::new(h, Arc::new(crate::wire::now_ms))
}

/// The artifact store under `<data>/releases/files`.
pub fn files(data: &Path) -> LocalFiles {
    LocalFiles::new(root(data).join("files"))
}

/// Make `dir` (and parents) 0700 if missing; an existing dir is left as is.
pub fn ensure(dir: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir)
}

/// The releases plugin over `store` and `data` (the product data dir).
pub fn plugin(store: &Store, data: &Path) -> Arc<dyn Plugin> {
    if let Err(e) = ensure(&inbox(data)) {
        tracing::error!(error = %e, "releases inbox");
    }
    Arc::new(Releases::new(shelf(store), files(data)))
}
