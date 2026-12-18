#![allow(dead_code)]
use lilith_skin::{Engine, FontCatalog, Pack};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
pub fn fonts() -> FontCatalog {
    FontCatalog::load(&repo().join("ui/kit/fonts/fonts.toml")).unwrap()
}
/// Copy a shipped skin into `dest/<name>` and add template files.
pub fn skin(dest: &Path, name: &str, templates: &[(&str, &str)]) -> PathBuf {
    let src = repo().join("skins").join(name);
    let to = dest.join(name);
    fs::create_dir_all(to.join("templates")).unwrap();
    for f in ["skin.toml", "tokens.css"] {
        fs::copy(src.join(f), to.join(f)).unwrap();
    }
    for (n, body) in templates {
        let p = to.join("templates").join(n);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
    to
}
pub fn engine(dest: &Path, product: &[(&str, &str)]) -> Engine {
    let d = skin(
        dest,
        "nocturne",
        &[
            ("page.html", "default:{{ skin.id }}"),
            ("base.html", "base"),
        ],
    );
    let pack = Pack::load(&d, &fonts()).unwrap();
    let prod: BTreeMap<_, _> = product
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Engine::new(pack, prod, fonts()).unwrap()
}
