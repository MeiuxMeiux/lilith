//! SECURITY-REVIEW-1 P9: the shelf holds a walled `PluginStore`, so a core table read
//! through it is refused; its own tables still work.

use crate::common;

use std::sync::Arc;

use common::{rel, sha, store, walled};
use lilith_plugin_releases::Shelf;

#[test]
fn core_tables_through_the_handle_are_refused() {
    let s = store("rel-wall");
    s.write(|c| c.execute("CREATE TABLE users (id TEXT PRIMARY KEY)", ()))
        .unwrap();
    let h = walled(&s);
    let e = h
        .read(|c| c.all::<(String,)>("SELECT id FROM users", ()))
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let shelf = Shelf::new(h, Arc::new(|| 1));
    shelf
        .publish(&rel("v0.1.0", &[("linux", &sha('a'))]), "owner")
        .unwrap();
    assert_eq!(
        shelf.list("beta").unwrap().len(),
        1,
        "own tables still work"
    );
}
