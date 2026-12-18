//! DS-42: shipped fonts become same-origin `@font-face` rules (swap, versioned URL), only
//! manifest-listed files are servable, and a pack without `[[font]]` adds nothing.
mod common;
use common::{fonts, repo};
use lilith_skin::render::{font_asset, font_faces};
use lilith_skin::Pack;
use std::fs;

const FIXTURE: &str = "crates/lilith-skin/tests/fixtures/product/nocturne-night";
const WOFF: &[u8] = b"wOF2\0\x01\0\0rest";

fn pack(extra: &str, assets: &[(&str, &[u8])]) -> Pack {
    let src = repo().join(FIXTURE);
    let toml = fs::read_to_string(src.join("skin.toml")).unwrap();
    let mut f = vec![
        ("skin.toml".into(), format!("{toml}{extra}").into_bytes()),
        (
            "tokens.css".into(),
            fs::read(src.join("tokens.css")).unwrap(),
        ),
    ];
    f.extend(
        assets
            .iter()
            .map(|(n, b)| (format!("assets/{n}"), b.to_vec())),
    );
    Pack::from_files(f, &fonts()).unwrap()
}

const DECL: &str = "\n[[font]]\nfamily = \"Nocturne Sans\"\nfile = \"assets/fonts/ns.woff2\"\n\
                    license = \"OFL-1.1\"\n";

#[test]
fn shipped_fonts_get_same_origin_swap_faces() {
    let p = pack(DECL, &[("fonts/ns.woff2", WOFF), ("note.txt", b"hi")]);
    let css = font_faces(&p, |b| format!("{}", b.len()));
    assert_eq!(
        css,
        "@font-face{font-family:\"Nocturne Sans\";src:url(\"/assets/skin/nocturne-night/\
         fonts/ns.woff2?v=12\") format(\"woff2\");font-display:swap}\n"
    );
    assert!(!css.contains("http"), "{css}");
    assert_eq!(font_asset(&p, "fonts/ns.woff2"), Some(WOFF));
    for bad in [
        "note.txt",
        "ns.woff2",
        "../fonts/ns.woff2",
        "fonts/../fonts/ns.woff2",
        "",
    ] {
        assert_eq!(font_asset(&p, bad), None, "{bad}");
    }
}

#[test]
fn a_pack_without_fonts_adds_nothing() {
    let p = pack("", &[("fonts/ns.woff2", WOFF)]);
    assert_eq!(font_faces(&p, |_| unreachable!()), "");
    assert_eq!(font_asset(&p, "fonts/ns.woff2"), None); // present, but not a [[font]]
}
