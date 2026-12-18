//! Roadmap plugin wiring: Board over a store handle walled to `roadmap_` (P9), with `is_member` answered live
//! from lilith-auth users (exists and not deleted), never from a token.

use std::sync::Arc;

use lilith_auth::rbac;
use lilith_plugin_roadmap::{Board, IsMember, Roadmap};
use lilith_sdk::Plugin;
use lilith_store::{PluginStore, Store, Ulid};

/// Live member check: a well-formed user id whose account exists and is not deleted.
pub fn is_member(store: Store) -> IsMember {
    Arc::new(move |id: &str| {
        let Ok(user) = id.parse::<Ulid>() else {
            return false;
        };
        matches!(store.read(|c| Ok(rbac::role_of(c, user).is_ok())), Ok(true))
    })
}

/// Roadmap's table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "roadmap_";

/// A board over `store`, walled to [`PREFIX`], with the live member check.
pub fn board(store: &Store) -> Board {
    // PREFIX is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), PREFIX).expect("roadmap prefix");
    Board::new(handle, Arc::new(super::now_ms), is_member(store.clone()))
}

/// The roadmap plugin over `store`.
pub fn plugin(store: &Store) -> Arc<dyn Plugin> {
    Arc::new(Roadmap::new(board(store)))
}
