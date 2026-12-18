//! DS-57: the six artist kit flavors (skins/artist-*) load as product packs (the way a kit
//! site carries its pick): no skip, id = dir, layout and motion preset as written.
mod common;
use common::{fonts, repo};
use lilith_skin::load_product;
use std::fs;

const SKINS: [&str; 6] = ["lantern", "pulse", "salon", "signal", "cassette", "gallery"];

#[test]
fn six_artist_flavors_load_as_product_packs() {
    let t = tempfile::tempdir().unwrap();
    for s in SKINS {
        let (src, to) = (
            repo().join("skins").join(format!("artist-{s}")),
            t.path().join(format!("artist-{s}")),
        );
        fs::create_dir_all(&to).unwrap();
        for f in ["skin.toml", "tokens.css"] {
            fs::copy(src.join(f), to.join(f)).unwrap();
        }
    }
    let p = load_product(t.path(), &fonts());
    assert!(p.skipped.is_empty(), "{:?}", p.skipped);
    assert_eq!(p.packs.len(), 6);
    for pack in &p.packs {
        assert!(pack.manifest.id.starts_with("artist-"));
        assert_eq!(pack.manifest.layout.tokens().len(), 3);
    }
}
