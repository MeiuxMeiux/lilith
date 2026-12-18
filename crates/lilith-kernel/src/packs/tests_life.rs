//! Lifecycle: additive install, uninstall restores the previous state, signatures shown,
//! skins handed to the skin loader.

use std::path::Path;

use super::tests_util::{installer, manifest, pack, signed, store, zip_of};
use super::{active, fingerprint, list, Reject};

#[test]
fn uninstall_restores_previous_state_and_keeps_files() {
    let (t, s) = (tempfile::tempdir().unwrap(), store());
    let inst = installer(t.path());
    let v1 = inst
        .install(&s, &pack("nocturne-hero", "1.0.0", &[]))
        .unwrap();
    let extra: &[(&str, &[u8])] = &[("files/cta.toml", b"label = \"Join\"\n")];
    let v2 = inst
        .install(&s, &pack("nocturne-hero", "2.0.0", extra))
        .unwrap();
    assert_eq!(v2.prev, Some(v1.seq));
    assert_ne!(v1.dir, v2.dir);
    assert_eq!(
        active(&s, "nocturne-hero").unwrap().unwrap().version,
        "2.0.0"
    );
    // Re-installing the active digest records nothing new.
    let again = inst
        .install(&s, &pack("nocturne-hero", "2.0.0", extra))
        .unwrap();
    assert_eq!(again.seq, v2.seq);

    let u = inst.uninstall(&s, "nocturne-hero").unwrap();
    assert_eq!(u.removed.seq, v2.seq);
    let back = u.restored.unwrap();
    assert_eq!((back.seq, back.version.as_str()), (v1.seq, "1.0.0"));
    assert_eq!(active(&s, "nocturne-hero").unwrap().unwrap().seq, v1.seq);
    // Nothing deleted: both dirs and all three rows remain.
    assert!(Path::new(&v2.dir).join("cta.toml").is_file());
    assert!(Path::new(&v1.dir).join("hero.toml").is_file());
    let states: Vec<String> = list(&s).unwrap().into_iter().map(|r| r.state).collect();
    assert_eq!(states, ["active", "uninstalled"]);

    let u = inst.uninstall(&s, "nocturne-hero").unwrap();
    assert_eq!(u.restored, None);
    assert_eq!(active(&s, "nocturne-hero").unwrap(), None);
    let r = inst.uninstall(&s, "nocturne-hero").unwrap_err();
    assert_eq!(r, Reject::NotInstalled("nocturne-hero".into()));
}

#[test]
fn signature_is_verified_and_fingerprint_exposed() {
    let (t, s) = (tempfile::tempdir().unwrap(), store());
    let m = manifest("nocturne-mail", "1", "mail");
    let files: &[(&str, &[u8])] = &[
        ("pack.toml", m.as_bytes()),
        ("files/welcome.html", b"<p>Welcome to Nocturne.</p>"),
    ];
    let (z, public) = signed(files, 7);
    let mut inst = installer(t.path());
    let row = inst.install(&s, &z).unwrap();
    assert_eq!(row.signer.as_deref(), Some(fingerprint(&public).as_str()));
    assert!(row.signer.unwrap().starts_with("ed25519:"));
    assert!(!row.trusted);

    inst.require_trusted = true;
    let unsigned = pack("nocturne-plain", "1", &[]);
    assert_eq!(inst.install(&s, &unsigned).unwrap_err(), Reject::Untrusted);
    let (other, _) = signed(
        &[("pack.toml", manifest("nocturne-o", "1", "mail").as_bytes())],
        9,
    );
    assert_eq!(inst.install(&s, &other).unwrap_err(), Reject::Untrusted);
    inst.trusted.push(public);
    let (z2, _) = signed(&[files[0], ("files/w.html", b"<p>Hello</p>")], 7);
    assert!(inst.install(&s, &z2).unwrap().trusted);

    // A tampered payload under a valid-looking signature is refused.
    let (good, _) = signed(files, 7);
    let sig = zip::ZipArchive::new(std::io::Cursor::new(good)).unwrap();
    let sig_text = {
        let mut a = sig;
        let mut f = a.by_name("pack.sig").unwrap();
        let mut s = String::new();
        std::io::Read::read_to_string(&mut f, &mut s).unwrap();
        s
    };
    let tampered = zip_of(&[
        files[0],
        ("files/welcome.html", b"<p>Changed</p>"),
        ("pack.sig", sig_text.as_bytes()),
    ]);
    let r = inst.install(&s, &tampered).unwrap_err();
    assert_eq!(r, Reject::Signature("does not verify".into()));
}

#[test]
fn skin_packs_go_through_the_skin_loader() {
    let (t, s) = (tempfile::tempdir().unwrap(), store());
    let inst = installer(t.path());
    let m = manifest("nocturne-skin", "1", "skin");
    let skin_toml = include_bytes!("../../../../skins/nocturne/skin.toml");
    let css = include_bytes!("../../../../skins/nocturne/tokens.css");
    let z = zip_of(&[
        ("pack.toml", m.as_bytes()),
        ("files/skin.toml", skin_toml),
        ("files/tokens.css", css),
        ("files/templates/page.html", b"<main>{{ skin.id }}</main>"),
    ]);
    let row = inst.install(&s, &z).unwrap();
    assert_eq!(row.kind, "skin");
    lilith_skin::Pack::load(Path::new(&row.dir), &inst.fonts).unwrap();

    let broken = zip_of(&[("pack.toml", m.as_bytes()), ("files/skin.toml", skin_toml)]);
    let r = inst.install(&s, &broken).unwrap_err();
    assert!(matches!(r, Reject::Skin(_)), "{r}");
    assert_eq!(active(&s, "nocturne-skin").unwrap().unwrap().seq, row.seq);
}
