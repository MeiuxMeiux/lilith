//! DS-07: pack-shipped fonts are OFL woff2 under assets/, capped per pack; a shipped family
//! may stand in `[fonts]` without being vendored.
mod common;
use common::{fonts, repo};
use lilith_skin::{Pack, SkinError, MAX_FONT_FILES};
use std::fs;

const FIXTURE: &str = "crates/lilith-skin/tests/fixtures/product/nocturne-night";

fn files(toml_extra: &str, assets: &[(&str, &[u8])]) -> Vec<(String, Vec<u8>)> {
    let src = repo().join(FIXTURE);
    let toml = fs::read_to_string(src.join("skin.toml")).unwrap();
    let mut f = vec![
        (
            "skin.toml".into(),
            format!("{toml}{toml_extra}").into_bytes(),
        ),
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
    f
}

fn font(family: &str, file: &str, license: &str) -> String {
    format!("\n[[font]]\nfamily = \"{family}\"\nfile = \"{file}\"\nlicense = \"{license}\"\n")
}

#[test]
fn shipped_fonts_are_ofl_woff2_within_the_cap() {
    let woff = b"wOF2\0\x01\0\0rest";
    let decl = font("Nocturne Sans", "assets/fonts/ns.woff2", "OFL-1.1");
    let ok = files(&decl, &[("fonts/ns.woff2", woff)]);
    let p = Pack::from_files(ok, &fonts()).unwrap();
    assert_eq!(p.manifest.font_files[0].family, "Nocturne Sans");
    // a declared family may stand in [fonts] without being vendored
    let body = files(&decl, &[("fonts/ns.woff2", woff)]);
    let body: Vec<_> = body
        .into_iter()
        .map(|(n, b)| {
            let s = String::from_utf8_lossy(&b)
                .replace("body = \"Albert Sans\"", "body = \"Nocturne Sans\"");
            (n.clone(), if n == "skin.toml" { s.into_bytes() } else { b })
        })
        .collect();
    assert_eq!(
        Pack::from_files(body, &fonts())
            .unwrap()
            .manifest
            .fonts
            .body,
        "Nocturne Sans"
    );
    let refuse = |extra: String, assets: &[(&str, &[u8])]| match Pack::from_files(
        files(&extra, assets),
        &fonts(),
    ) {
        Err(SkinError::BadManifest(_) | SkinError::TooLarge(_)) => {}
        other => panic!("{extra}: {other:?}"),
    };
    refuse(
        font("N", "assets/fonts/ns.woff2", "Apache-2.0"),
        &[("fonts/ns.woff2", woff)],
    );
    refuse(
        font("N", "assets/fonts/ns.ttf", "OFL-1.1"),
        &[("fonts/ns.ttf", woff)],
    );
    refuse(
        font("N", "assets/fonts/ns.woff2", "OFL-1.1"),
        &[("fonts/ns.woff2", b"OTTO....")],
    );
    refuse(font("N", "assets/fonts/none.woff2", "OFL-1.1"), &[]);
    refuse(
        font("N<x>", "assets/fonts/ns.woff2", "OFL-1.1"),
        &[("fonts/ns.woff2", woff)],
    );
    let many = (0..=MAX_FONT_FILES).map(|_| font("N", "assets/fonts/ns.woff2", "OFL-1.1"));
    refuse(many.collect(), &[("fonts/ns.woff2", woff)]);
    let big = [b"wOF2".as_slice(), &vec![0u8; 200 * 1024]].concat();
    let fonts3: String = (0..3)
        .map(|i| font("N", &format!("assets/f{i}.woff2"), "OFL-1.1"))
        .collect();
    refuse(
        fonts3,
        &[("f0.woff2", &big), ("f1.woff2", &big), ("f2.woff2", &big)],
    );
}
