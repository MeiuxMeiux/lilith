//! B10-01: hostile input refused; the tree holds no secret placeholders and no names
//! from the private scrub list.
mod common;
use common::*;

#[test]
fn hostile_names_and_values_refused() {
    let t = tempfile::tempdir().expect("tempdir");
    let d = t.path().to_str().expect("utf8");
    for name in [
        "../x",
        "Nocturne",
        "noc turne",
        "a/b",
        "",
        ".hidden",
        "x-",
        "noc..turne",
        "NOCTURNE",
    ] {
        let out = lilith(&["new", name, "--dir", d, "--no-git"]);
        assert_eq!(out.status.code(), Some(2), "name {name:?} accepted");
    }
    for bad in [
        ["--domain", "../evil"],
        ["--domain", "Nocturne.Example"],
        ["--domain", "nodot"],
        ["--plugins", "content,../x"],
        ["--skin", "../skins"],
        ["--targets", "web,macos"],
    ] {
        let out = lilith(&["new", "nocturne", "--dir", d, "--no-git", bad[0], bad[1]]);
        assert_eq!(out.status.code(), Some(2), "{bad:?} accepted");
    }
    assert!(files(t.path()).is_empty(), "a refused run wrote files");
}

#[test]
fn foreign_nonempty_dir_needs_yes() {
    let t = tempfile::tempdir().expect("tempdir");
    std::fs::write(t.path().join("notes.txt"), "mine\n").expect("write");
    assert_eq!(new_json(t.path(), &[]).0, 3, "needs a human");
    assert_eq!(files(t.path()).len(), 1);
    assert_eq!(new_json(t.path(), &["--yes"]).0, 0);
}

#[test]
fn brief_file_feeds_inputs_and_flags_win() {
    let t = tempfile::tempdir().expect("tempdir");
    let brief = t.path().join("brief.toml");
    let body = "name = \"nocturne\"\ndomain = \"nocturne.example\"\nplugins = [\"mail\"]\n";
    std::fs::write(&brief, body).expect("write");
    let dir = t.path().join("out");
    let b = brief.to_str().expect("utf8");
    let (code, v) = new_json(&dir, &["--brief", b, "--skin", "dusk"]);
    assert_eq!(code, 0, "{v}");
    let toml = std::fs::read_to_string(dir.join("lilith.toml")).expect("read");
    assert!(toml.contains("plugins = [\"mail\"]") && toml.contains("skin = \"dusk\""));
    std::fs::write(&brief, "name = \"x\"\napi_token = \"y\"\n").expect("write");
    assert_eq!(
        new_json(&t.path().join("o2"), &["--brief", b]).0,
        2,
        "unknown key"
    );
}

fn private_patterns() -> Vec<String> {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../oss/scrub-patterns.txt");
    let text = std::fs::read_to_string(p).unwrap_or_default();
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once(':').map(|(_, rx)| rx.trim().to_string()))
        .collect()
}

#[test]
fn tree_has_no_secret_placeholders_or_private_names() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let all = "content,community,mail,funnels,genart,feedback,telemetry,licensing";
    // a fake checkout beside the product: the recorded lilith path must not be a host path
    let lilith = t.path().join("lilith");
    for k in ["lilith-sdk", "lilith-kernel"] {
        let c = lilith.join("crates").join(k);
        std::fs::create_dir_all(&c).expect("mkdir");
        std::fs::write(c.join("Cargo.toml"), "").expect("fake");
    }
    let l = lilith.to_str().expect("utf8");
    // full implies targets web, desktop, cli, daemon: every crate organ's Cargo.toml
    let (code, v) = new_json(
        &dir,
        &["--profile", "full", "--plugins", all, "--lilith-path", l],
    );
    assert_eq!(code, 0, "{v}");
    let secretish = [
        "secret",
        "token",
        "password",
        "passwd",
        "api_key",
        "private_key",
    ];
    for p in files(&dir) {
        let rel = p
            .strip_prefix(&dir)
            .expect("rel")
            .to_string_lossy()
            .to_lowercase();
        let base = rel.rsplit('/').next().unwrap_or_default();
        assert!(!base.starts_with(".env"), "env file {rel}");
        for ext in [".pem", ".key", ".p12", ".age", ".db", ".sqlite"] {
            assert!(!base.ends_with(ext), "forbidden file {rel}");
        }
        assert!(
            !base.contains("key") && !base.contains("secret"),
            "key-like file {rel}"
        );
        let text = std::fs::read_to_string(&p).expect("utf8 file");
        for line in text.lines().map(str::to_lowercase) {
            let field = line
                .split('=')
                .next()
                .unwrap_or_default()
                .trim()
                .to_string();
            let assign = line.contains('=') && !field.contains(' ') && !field.is_empty();
            if assign && !rel.ends_with(".sh") {
                assert!(
                    !secretish.iter().any(|s| field.contains(s)),
                    "{rel}: {line}"
                );
            }
            assert!(
                !line.contains("/home/") && !line.contains("changeme"),
                "{rel}: {line}"
            );
        }
        for rx in private_patterns() {
            let hit = std::process::Command::new("grep")
                .args(["-qEi", "--", &rx])
                .arg(&p)
                .status()
                .is_ok_and(|s| s.success());
            assert!(!hit, "private scrub pattern hit in {rel}");
        }
    }
}
