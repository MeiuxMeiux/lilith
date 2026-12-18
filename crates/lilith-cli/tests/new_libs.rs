//! W3-01 (was W1-41's commented lines): a generated product links the shared lilith
//! libraries live, each crate organ with only the features src/new/libs.rs lists. This
//! test reads `cargo tree` (offline, no build) per profile: cli and daemon stay free of
//! web, Tauri and async crates (cli also of SQLite); site gets the named full host.
//! Evidence: `cargo test -p lilith-cli --test new_libs -- --nocapture`.
mod common;
use common::*;
use std::path::Path;
use std::process::Command;

const WEB: &[&str] = &[
    "tauri", "wry", "webkit", "webview", "axum", "hyper", "tokio", "reqwest", "tower",
];

/// This checkout's lock: same versions, so offline resolution never reaches the network.
fn lock(dir: &Path) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    std::fs::copy(repo, dir.join("Cargo.lock")).expect("lock");
}

/// (crate name, activated features) per line of `cargo tree -p pkg`, deduplicated.
fn tree(dir: &Path, pkg: &str) -> Vec<(String, String)> {
    let out = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--offline",
            "-q",
            "-e",
            "normal",
            "--prefix",
            "none",
        ])
        .args(["-f", "{p}|{f}", "-p", pkg])
        .current_dir(dir)
        .output()
        .expect("cargo tree");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "cargo tree -p {pkg}: {err}");
    let mut v: Vec<(String, String)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let (p, f) = l.trim_end_matches(" (*)").split_once('|')?;
            Some((p.split_whitespace().next()?.to_string(), f.to_string()))
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

/// (profile, crate dir, package, lean, must have, kernel features, sdk features)
type Case = (
    &'static str,
    &'static str,
    &'static str,
    bool,
    &'static [&'static str],
    &'static str,
    &'static str,
);

#[test]
fn generated_crates_link_lilith_with_only_their_features() {
    let t = tempfile::tempdir().expect("tempdir");
    // site: sdk `default` comes from the kernel's `server` dep, kernel `default` from lilithd.
    let cases: &[Case] = &[
        ("cli", "apps/cli", "nocturne", true, &[], "", ""),
        (
            "daemon",
            "apps/daemon",
            "nocturne-daemon",
            true,
            &["rusqlite"],
            "store",
            "",
        ),
        ("desktop", "apps/cli", "nocturne", true, &[], "", ""),
        (
            "site",
            "apps/server",
            "nocturne-server",
            false,
            &["axum", "tokio"],
            "default,server,store",
            "default,host,http,store",
        ),
    ];
    for (profile, rel, pkg, lean, must, kf, sf) in cases {
        let dir = t.path().join(profile);
        let (code, v) = new_json(&dir, &["--profile", profile]);
        assert_eq!(code, 0, "{v}");
        let cargo = std::fs::read_to_string(dir.join(rel).join("Cargo.toml")).expect(rel);
        assert!(
            cargo.contains("\n[dependencies]\nlilith-kernel = "),
            "{rel} not live"
        );
        lock(&dir);
        let crates = tree(&dir, pkg);
        let feats = |k: &str| crates.iter().find(|c| c.0 == k).map(|c| c.1.clone());
        assert_eq!(feats("lilith-kernel").as_deref(), Some(*kf), "{profile}");
        assert_eq!(feats("lilith-sdk").as_deref(), Some(*sf), "{profile}");
        let mut lacks: Vec<&str> = WEB.iter().filter(|_| *lean).copied().collect();
        if *profile != "daemon" && *lean {
            lacks.push("rusqlite");
        }
        for w in lacks {
            let hit: Vec<&String> = crates
                .iter()
                .map(|c| &c.0)
                .filter(|c| c.contains(w))
                .collect();
            assert!(hit.is_empty(), "{profile}: {w} in tree: {hit:?}");
        }
        for m in must.iter() {
            assert!(crates.iter().any(|c| c.0 == *m), "{profile}: {m} missing");
        }
        eprintln!(
            "profile {profile:8} links lilith-kernel [{kf}] + lilith-sdk [{sf}]: {:3} crates",
            crates.len()
        );
    }
}

#[test]
fn lilith_path_is_checked_and_recorded() {
    let t = tempfile::tempdir().expect("tempdir");
    let not = t.path().to_str().expect("utf8");
    let (code, _) = new_json(&t.path().join("a"), &["--lilith-path", not]);
    assert_eq!(code, 2, "a dir without crates/lilith-sdk is refused");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let repo = repo.canonicalize().expect("repo");
    let dir = t.path().join("b");
    let r = repo.to_str().expect("utf8");
    let (code, v) = new_json(&dir, &["--profile", "cli", "--lilith-path", r]);
    assert_eq!(code, 0, "{v}");
    let cargo = std::fs::read_to_string(dir.join("apps/cli/Cargo.toml")).expect("cargo");
    assert!(cargo.contains("/crates/lilith-sdk\""), "{cargo}");
    assert!(!cargo.contains("<lilith>"), "{cargo}");
}
