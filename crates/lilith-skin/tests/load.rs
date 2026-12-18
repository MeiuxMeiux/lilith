mod common;
use common::*;
use lilith_skin::{Pack, SkinError};
use std::fs;

#[test]
fn all_shipped_skins_load() {
    let (mut n, mut artist) = (0, 0);
    for e in fs::read_dir(repo().join("skins")).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            let pack = Pack::load(&p, &fonts()).unwrap_or_else(|e| panic!("{p:?}: {e}"));
            assert!(pack.tokens.contains_key("bg"));
            match p
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("artist-")
            {
                true => artist += 1,
                false => n += 1,
            }
        }
    }
    assert_eq!(n, 7); // six data skins + vesper (the default since 11-20)
    assert_eq!(artist, 6); // DS-57 artist kit flavors (product packs, not embedded)
}

fn load_err(f: impl FnOnce(&std::path::Path)) -> SkinError {
    let t = tempfile::tempdir().unwrap();
    let d = skin(t.path(), "paper", &[]);
    f(&d);
    Pack::load(&d, &fonts()).unwrap_err()
}

#[test]
fn manifest_problems_are_typed() {
    assert!(matches!(
        load_err(|d| fs::write(d.join("skin.toml"), "name = [").unwrap()),
        SkinError::BadManifest(_)
    ));
    let extra = |d: &std::path::Path| {
        let t = fs::read_to_string(d.join("skin.toml")).unwrap();
        fs::write(d.join("skin.toml"), format!("evil = 1\n{t}")).unwrap();
    };
    assert!(matches!(load_err(extra), SkinError::BadManifest(_)));
    let font = |d: &std::path::Path| {
        let t = fs::read_to_string(d.join("skin.toml"))
            .unwrap()
            .replace("Lora", "Comic Sans");
        fs::write(d.join("skin.toml"), t).unwrap();
    };
    assert_eq!(load_err(font), SkinError::UnknownFont("Comic Sans".into()));
}

#[test]
fn token_problems_are_typed() {
    let e = load_err(|d| fs::write(d.join("tokens.css"), ":root { --li-bg: #000000; }").unwrap());
    assert!(matches!(e, SkinError::MissingToken(_)));
    let e = load_err(|d| {
        let t = fs::read_to_string(d.join("tokens.css")).unwrap();
        let bad = t
            .lines()
            .find(|l| l.trim().starts_with("--li-accent:"))
            .unwrap()
            .to_string();
        fs::write(d.join("tokens.css"), t.replace(&bad, "  --li-accent: red;")).unwrap();
    });
    assert_eq!(e, SkinError::BadColor("--li-accent".into()));
}

#[test]
fn symlink_in_pack_is_rejected_at_load() {
    let e = load_err(|d| {
        std::os::unix::fs::symlink("/etc/passwd", d.join("templates/x.html")).unwrap()
    });
    assert!(matches!(e, SkinError::Symlink(_)));
    let e = load_err(|d| std::os::unix::fs::symlink("/etc", d.join("assets")).unwrap());
    assert!(matches!(e, SkinError::Symlink(_)));
}

#[test]
fn stray_files_rejected() {
    let e = load_err(|d| fs::write(d.join("run.sh"), "x").unwrap());
    assert!(matches!(e, SkinError::UnsafePath(_)));
}
