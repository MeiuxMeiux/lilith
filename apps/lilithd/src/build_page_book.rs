//! REL-03: the `/build` offer book is read at boot, never compiled in. The product names it in
//! its own lilith.toml (`[offer] book = "offer/price-book.toml"`, relative to the product dir,
//! the parent of the data dir); no key = `/build` is not mounted. A book that is missing or
//! fails to decode also leaves `/build` unmounted (logged): never a half-priced page.

use std::path::{Path, PathBuf};

use lilith_pricing::Offer;

/// The book path named by `<product>/lilith.toml` `[offer] book`, if any.
fn named(product: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(product.join("lilith.toml")).ok()?;
    let t: toml::Table = toml::from_str(&text).ok()?;
    let book = t.get("offer")?.as_table()?.get("book")?.as_str()?.trim();
    (!book.is_empty()).then(|| product.join(book))
}

/// The decoded book for the product whose data dir is `data`; `None` = `/build` off.
pub(crate) fn load(data: &Path) -> Option<Offer> {
    let path = named(data.parent()?)?;
    let text = std::fs::read_to_string(&path)
        .map_err(|e| eprintln!("lilithd: /build off: {}: {e}", path.display()))
        .ok()?;
    Offer::from_toml(&text)
        .map_err(|e| eprintln!("lilithd: /build off: {}: {e}", path.display()))
        .ok()
}
