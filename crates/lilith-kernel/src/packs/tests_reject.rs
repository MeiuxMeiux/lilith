//! Every refusal is typed: scripts by content, handlers, script URLs, SVG, traversal,
//! symlinks, size caps and bombs.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;

use super::tests_util::{installer, manifest, pack, store, zip_of};
use super::{Reject, MAX_FILE};

fn refuse(extra: &[(&str, &[u8])]) -> Reject {
    let t = tempfile::tempdir().unwrap();
    installer(t.path())
        .install(&store(), &pack("nocturne-x", "1.0.0", extra))
        .unwrap_err()
}

#[test]
fn scripts_are_found_by_content_not_extension() {
    let r = refuse(&[("files/readme.txt", b"const x = 1;\nfetch('/k')\n")]);
    assert!(
        matches!(r, Reject::Script { ref why, .. } if why == "const"),
        "{r}"
    );
    let r = refuse(&[("files/logo.png", b"\x7fELF\x02\x01\x01")]);
    assert!(
        matches!(r, Reject::Script { ref why, .. } if why == "executable"),
        "{r}"
    );
    let r = refuse(&[("files/run.toml", b"#!/bin/sh\necho hi\n")]);
    assert!(
        matches!(r, Reject::Script { ref why, .. } if why == "shebang"),
        "{r}"
    );
    let r = refuse(&[("files/a.html", b"<p>hi</p><SCRIPT>alert(1)</SCRIPT>")]);
    assert!(matches!(r, Reject::Script { .. }), "{r}");
    let r = refuse(&[("files/a.bin", &[0xff, 0xfe, 0x00, 0x9f])]);
    assert_eq!(r, Reject::UnknownType("files/a.bin".into()));
}

#[test]
fn media_magic_needs_a_matching_extension() {
    // Polyglot: a GIF header does not make an .html file inert; the text check runs.
    let r = refuse(&[("files/x.html", b"GIF89a<script>alert(1)</script>")]);
    assert!(matches!(r, Reject::Script { .. }), "{r}");
    // Binary image bytes under a text name are not UTF-8: unknown type.
    let png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\xff";
    let r = refuse(&[("files/logo.html", png)]);
    assert_eq!(r, Reject::UnknownType("files/logo.html".into()));
    // The same bytes under their own extension (any case) pass; webp checks RIFF/WEBP.
    let (t, webp) = (tempfile::tempdir().unwrap(), b"RIFF\x04\0\0\0WEBPVP8 \xff");
    let files: &[(&str, &[u8])] = &[("files/logo.PNG", png), ("files/a.webp", webp)];
    installer(t.path())
        .install(&store(), &pack("nocturne-m", "1", files))
        .unwrap();
}

#[test]
fn handlers_and_script_urls_are_refused() {
    let r = refuse(&[("files/mail.html", b"<a href=\"/x\" onclick=\"go()\">Go</a>")]);
    assert_eq!(r, Reject::EventHandler("files/mail.html".into()));
    let r = refuse(&[("files/m.html", b"<img src=x\n  OnError = 'x'>")]);
    assert!(matches!(r, Reject::EventHandler(_)), "{r}");
    let r = refuse(&[("files/m.html", b"<a href=\"java\tscript:go()\">x</a>")]);
    assert_eq!(r, Reject::ScriptUrl("files/m.html".into()));
    let r = refuse(&[(
        "files/m.html",
        b"<a href=\"&#106;avascript&#58;go()\">x</a>",
    )]);
    assert!(matches!(r, Reject::ScriptUrl(_)), "{r}");
    // Prose that merely mentions words is fine; so is a template with a plain link.
    let t = tempfile::tempdir().unwrap();
    let ok = pack(
        "nocturne-ok",
        "1",
        &[(
            "files/mail.html",
            b"<p>Let us know. Import your list, one = 1.</p><a href=\"/online\">On</a>",
        )],
    );
    installer(t.path()).install(&store(), &ok).unwrap();
}

#[test]
fn unsafe_svg_is_refused() {
    let r = refuse(&[("files/i.svg", b"<svg><foreignObject/></svg>")]);
    assert!(matches!(r, Reject::Svg { .. }), "{r}");
    let r = refuse(&[(
        "files/i.svg",
        b"<svg><image href=\"https://x.test/a.png\"/></svg>",
    )]);
    assert!(
        matches!(r, Reject::Svg { ref why, .. } if why == "external reference"),
        "{r}"
    );
    let r = refuse(&[("files/i.svg", b"<svg onload=\"x()\"></svg>")]);
    assert!(matches!(r, Reject::EventHandler(_)), "{r}");
    let t = tempfile::tempdir().unwrap();
    let ok =
        b"<svg viewBox=\"0 0 4 4\"><use href=\"#a\"/><path fill=\"url(#g)\" d=\"M0 0\"/></svg>";
    let p = pack("nocturne-svg", "1", &[("files/i.svg", ok)]);
    installer(t.path()).install(&store(), &p).unwrap();
}

#[test]
fn traversal_absolute_and_symlink_entries_are_refused() {
    let m = manifest("nocturne-x", "1", "mail");
    for bad in [
        "files/../../etc/x",
        "/abs/x",
        "files\\..\\x",
        "files/./x",
        "c:/x",
    ] {
        let z = zip_of(&[("pack.toml", m.as_bytes()), (bad, b"hi")]);
        let t = tempfile::tempdir().unwrap();
        let r = installer(t.path()).install(&store(), &z).unwrap_err();
        assert!(matches!(r, Reject::Traversal(_)), "{bad}: {r}");
    }
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default();
    w.start_file("pack.toml", opt).unwrap();
    w.write_all(m.as_bytes()).unwrap();
    w.add_symlink("files/link", "/etc/passwd", opt).unwrap();
    let z = w.finish().unwrap().into_inner();
    let t = tempfile::tempdir().unwrap();
    let r = installer(t.path()).install(&store(), &z).unwrap_err();
    assert_eq!(r, Reject::Symlink("files/link".into()));
    let r = refuse(&[("other/x.toml", b"a = 1")]);
    assert_eq!(r, Reject::Layout("other/x.toml".into()));
}

#[test]
fn size_caps_and_bombs_are_refused() {
    // Incompressible-ish text over the per-file cap.
    let big: Vec<u8> = (0..MAX_FILE + 10)
        .map(|i| b'a' + ((i * 7919 % 26) as u8))
        .collect();
    let r = refuse(&[("files/big.txt", &big)]);
    assert_eq!(r, Reject::FileTooLarge("files/big.txt".into()));
    // 900 KiB of one byte deflates ~1000:1.
    let bomb = vec![b'a'; 900 * 1024];
    let r = refuse(&[("files/bomb.txt", &bomb)]);
    assert_eq!(r, Reject::Ratio("files/bomb.txt".into()));
    let t = tempfile::tempdir().unwrap();
    let r = installer(t.path()).install(&store(), &vec![0u8; super::MAX_ARCHIVE + 1]);
    assert_eq!(r.unwrap_err(), Reject::TotalTooLarge);
}
