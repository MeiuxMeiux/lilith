//! W1-10: the skin builder's export (a stored deterministic zip, emitted byte-identical by
//! ui/admin/skins/test/pack.test.js) installs through packs::Installer; a builder-shaped
//! pack carrying a script is refused with the kernel's own Reject and nothing on disk goes.
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use lilith_kernel::packs::{self, Installer, Reject, SCHEMA};
use lilith_skin::FontCatalog;
use lilith_store::Store;
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

const FIXTURE: &[u8] = include_bytes!("fixtures/nocturne-skin.zip");

fn store() -> Store {
    let s = Store::memory("packs").unwrap();
    s.write(|c| c.execute(SCHEMA, [])).unwrap();
    s
}

fn installer(root: &Path) -> Installer {
    let fonts = include_str!("../../../ui/kit/fonts/fonts.toml");
    Installer {
        root: root.to_path_buf(),
        trusted: Vec::new(),
        require_trusted: false,
        fonts: FontCatalog::from_toml(fonts).unwrap(),
    }
}

/// Every file under `dir` with its bytes, sorted.
fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let b = std::fs::read(&p).unwrap();
                out.push((p, b));
            }
        }
    }
    out.sort();
    out
}

/// The fixture's entries plus `extra`, rewritten stored (as the builder writes).
fn with_extra(extra: (&str, &[u8])) -> Vec<u8> {
    let mut src = zip::ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for i in 0..src.len() {
        let mut f = src.by_index(i).unwrap();
        let mut b = Vec::new();
        f.read_to_end(&mut b).unwrap();
        w.start_file(f.name().unwrap().to_string(), opt).unwrap();
        w.write_all(&b).unwrap();
    }
    w.start_file(extra.0, opt).unwrap();
    w.write_all(extra.1).unwrap();
    w.finish().unwrap().into_inner()
}

#[test]
fn builder_fixture_is_a_stored_kernel_pack() {
    let mut z = zip::ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut names = Vec::new();
    for i in 0..z.len() {
        let f = z.by_index(i).unwrap();
        assert_eq!(f.compression(), CompressionMethod::Stored);
        names.push(f.name().unwrap().to_string());
    }
    let want = [
        "files/assets/background.webp",
        "files/skin.toml",
        "files/tokens.css",
        "pack.toml",
    ];
    assert_eq!(names, want);
}

#[test]
fn builder_fixture_installs() {
    let tmp = tempfile::tempdir().unwrap();
    let (st, ins) = (store(), installer(tmp.path()));
    let row = ins.install(&st, FIXTURE).expect("builder export installs");
    assert_eq!(
        (row.id.as_str(), row.kind.as_str()),
        ("nocturne-velvet", "skin")
    );
    assert_eq!(
        (row.version.as_str(), row.name.as_str()),
        ("1.0.0", "Nocturne Velvet")
    );
    assert_eq!(row.state, "active");
    let dir = Path::new(&row.dir);
    for f in ["skin.toml", "tokens.css", "assets/background.webp"] {
        assert!(dir.join(f).is_file(), "{f}");
    }
    assert_eq!(
        packs::active(&st, "nocturne-velvet").unwrap(),
        Some(row.clone())
    );
    // Same bytes again: a no-op returning the active row.
    assert_eq!(ins.install(&st, FIXTURE).unwrap(), row);
}

#[test]
fn builder_pack_with_a_script_is_rejected_and_nothing_is_deleted() {
    let tmp = tempfile::tempdir().unwrap();
    let (st, ins) = (store(), installer(tmp.path()));
    let row = ins.install(&st, FIXTURE).unwrap();
    let before = tree(tmp.path());
    let bad = with_extra(("files/assets/boot.js", b"const x = 1;\n"));
    let err = ins.install(&st, &bad).unwrap_err();
    assert_eq!(
        err,
        Reject::Script {
            path: "files/assets/boot.js".into(),
            why: "script extension".into()
        }
    );
    let sneaky = with_extra(("files/assets/notes.txt", b"document.title = 1\n"));
    assert!(matches!(
        ins.install(&st, &sneaky),
        Err(Reject::Script { why, .. }) if why == "document."
    ));
    assert_eq!(tree(tmp.path()), before, "files on disk unchanged");
    assert_eq!(packs::active(&st, "nocturne-velvet").unwrap(), Some(row));
    assert_eq!(packs::list(&st).unwrap().len(), 1);
}
