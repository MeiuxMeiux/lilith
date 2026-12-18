//! DS-83: the six artist-* skin packs (repo skins/artist-*/) ship inside the CLI, so
//! `lilith new --skin artist-<x>` (flag or brief) writes them into <site>/site/skins/artist-<x>/
//! with no manual copy. Built-in skins (vesper, nocturne, ...) live in lilith-skin: no pack.
use super::render::File;

macro_rules! pack {
    ($s:literal) => {
        (
            $s,
            &[
                (
                    concat!("site/skins/", $s, "/skin.toml"),
                    include_str!(concat!("../../../../skins/", $s, "/skin.toml")),
                ),
                (
                    concat!("site/skins/", $s, "/tokens.css"),
                    include_str!(concat!("../../../../skins/", $s, "/tokens.css")),
                ),
            ],
        )
    };
}

/// (skin id, [(output path, file text)]) for every artist skin pack.
pub const PACKS: &[(&str, &[(&str, &str)])] = &[
    pack!("artist-cassette"),
    pack!("artist-gallery"),
    pack!("artist-lantern"),
    pack!("artist-pulse"),
    pack!("artist-salon"),
    pack!("artist-signal"),
];

/// The skin back when it is a built-in or a known artist pack; Err (usage) names the packs.
pub fn check(skin: String) -> Result<String, String> {
    if skin.starts_with("artist-") && !PACKS.iter().any(|(s, _)| *s == skin) {
        let known: Vec<&str> = PACKS.iter().map(|(s, _)| *s).collect();
        return Err(format!(
            "unknown skin {skin:?}; artist skins: {}",
            known.join(", ")
        ));
    }
    Ok(skin)
}

/// Add the picked artist pack's files when the plan has a site (a pack only dresses a site).
pub fn layer(skin: &str, organs: &[String], files: &mut Vec<File>) {
    if !organs.iter().any(|o| o == "site") {
        return;
    }
    for (path, text) in PACKS
        .iter()
        .filter(|(s, _)| *s == skin)
        .flat_map(|(_, f)| *f)
    {
        files.push(File {
            path,
            text: text.to_string(),
            exec: false,
        });
    }
}

#[cfg(test)]
#[test]
fn check_passes_builtins_and_packs_and_refuses_unknown_artist() {
    assert!(check("vesper".into()).is_ok() && check("artist-pulse".into()).is_ok());
    let e = check("artist-x".into()).unwrap_err();
    assert!(e.contains("artist-x") && e.contains("artist-signal"), "{e}");
}
