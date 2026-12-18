//! Test helpers: build pack zips in memory, an in-memory store, a temp-dir installer.

use std::io::{Cursor, Write};
use std::path::Path;

use ed25519_dalek::{Signer, SigningKey};
use lilith_skin::FontCatalog;
use lilith_store::Store;
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

use super::sign::{digest, sig_file, SIG_FILE};
use super::unzip::Entry;
use super::{Installer, SCHEMA};

pub fn store() -> Store {
    let s = Store::memory("packs").unwrap();
    s.write(|c| c.execute(SCHEMA, [])).unwrap();
    s
}

pub fn fonts() -> FontCatalog {
    FontCatalog::from_toml(include_str!("../../../../ui/kit/fonts/fonts.toml")).unwrap()
}

pub fn installer(root: &Path) -> Installer {
    Installer {
        root: root.to_path_buf(),
        trusted: Vec::new(),
        require_trusted: false,
        fonts: fonts(),
    }
}

pub fn manifest(id: &str, version: &str, kind: &str) -> String {
    format!(
        "id = \"{id}\"\nversion = \"{version}\"\nkind = \"{kind}\"\nname = \"Nocturne {kind}\"\n"
    )
}

/// A deflated zip of `files` in order.
pub fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, bytes) in files {
        w.start_file(*name, opt).unwrap();
        w.write_all(bytes).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// A valid section-presets pack plus any `extra` files.
pub fn pack(id: &str, version: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let m = manifest(id, version, "sections");
    let mut files: Vec<(&str, &[u8])> = vec![
        ("pack.toml", m.as_bytes()),
        (
            "files/hero.toml",
            b"title = \"Night falls\"\nlayout = \"split\"\n",
        ),
    ];
    files.extend_from_slice(extra);
    zip_of(&files)
}

/// `files` plus a `pack.sig` from a key derived from `seed` (a generated temp key).
pub fn signed(files: &[(&str, &[u8])], seed: u8) -> (Vec<u8>, [u8; 32]) {
    let key = SigningKey::from_bytes(&[seed; 32]);
    let entries: Vec<Entry> = files
        .iter()
        .map(|(n, b)| Entry {
            name: n.to_string(),
            bytes: b.to_vec(),
        })
        .collect();
    let sig = key.sign(&digest(&entries)).to_bytes();
    let public = key.verifying_key().to_bytes();
    let text = sig_file(&public, &sig);
    let mut all = files.to_vec();
    all.push((SIG_FILE, text.as_bytes()));
    (zip_of(&all), public)
}
