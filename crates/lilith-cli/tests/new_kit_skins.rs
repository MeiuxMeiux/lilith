//! DS-83: `lilith new --skin artist-<x>` (flag or brief) writes the repo's skins/artist-<x>/ pack
//! into <site>/site/skins/artist-<x>/, byte for byte; a re-run writes nothing; an unknown
//! artist-* skin is a usage error that writes nothing; a built-in skin copies no pack.
mod common;
use common::*;

const SKINS: &[&str] = &[
    "artist-cassette",
    "artist-gallery",
    "artist-lantern",
    "artist-pulse",
    "artist-salon",
    "artist-signal",
];
const PACK: &[&str] = &["skin.toml", "tokens.css"];

fn repo_skin(skin: &str, f: &str) -> String {
    let p = format!("{}/../../skins/{skin}/{f}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).expect("repo pack")
}

#[test]
fn each_artist_skin_scaffolds_its_pack_and_reruns_clean() {
    let t = tempfile::tempdir().expect("tempdir");
    for skin in SKINS {
        let dir = t.path().join(skin.replace("artist-", "n"));
        let args = ["--profile", "site", "--kit", "artist", "--skin", skin];
        let (code, v) = new_json(&dir, &args);
        assert_eq!(code, 0, "{v}");
        let created = names(&v, "created");
        for f in PACK {
            let rel = format!("site/skins/{skin}/{f}");
            assert!(created.contains(&rel), "{rel} not created: {created:?}");
            let got = std::fs::read_to_string(dir.join(&rel)).expect("written");
            assert_eq!(got, repo_skin(skin, f), "{rel} differs from the repo pack");
        }
        let n = std::fs::read_dir(dir.join("site/skins"))
            .expect("skins")
            .count();
        assert_eq!(n, 1, "only the picked pack is copied");
        let (code, v) = new_json(&dir, &args);
        assert_eq!(code, 0, "{v}");
        assert!(names(&v, "created").is_empty(), "re-run wrote {v}");
    }
}

#[test]
fn brief_skin_picks_the_pack() {
    let t = tempfile::tempdir().expect("tempdir");
    let brief = t.path().join("brief.toml");
    std::fs::write(&brief, "skin = \"artist-salon\"\n").expect("brief");
    let dir = t.path().join("nocturne");
    let b = brief.to_str().expect("utf8");
    let (code, v) = new_json(&dir, &["--profile", "site", "--brief", b]);
    assert_eq!(code, 0, "{v}");
    assert!(
        dir.join("site/skins/artist-salon/tokens.css").is_file(),
        "{v}"
    );
}

#[test]
fn unknown_artist_skin_is_a_usage_error_and_builtin_copies_nothing() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(&dir, &["--profile", "site", "--skin", "artist-nope"]);
    assert_eq!(code, 2, "{v}");
    let msg = v.to_string();
    assert!(
        msg.contains("artist-nope") && msg.contains("artist-lantern"),
        "{msg}"
    );
    assert!(!dir.exists(), "a usage error writes nothing");
    let (code, v) = new_json(&dir, &["--profile", "site", "--skin", "nocturne"]);
    assert_eq!(code, 0, "{v}");
    assert!(
        !dir.join("site/skins").exists(),
        "built-in skin needs no pack"
    );
}
