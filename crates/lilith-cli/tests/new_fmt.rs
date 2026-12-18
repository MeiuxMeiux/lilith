//! OH-29: a freshly scaffolded product's own Rust passes rustfmt (its `just lint` starts with
//! `cargo fmt --all -- --check`), also with a longer name widening the `{{name}}` lines.
//! rustfmt runs on the scaffold's files only: `cargo fmt --all` would walk into this
//! checkout through the path deps (and format it, without `--check`).
mod common;
use common::*;
use std::process::Command;

#[test]
fn scaffold_is_rustfmt_clean() {
    let t = tempfile::tempdir().expect("tempdir");
    for name in ["nocturne", "nocturne-night-gallery"] {
        let dir = t.path().join(name);
        let d = dir.to_str().expect("utf8 temp path");
        let all = "content,mail,curtain,intake,media,backups";
        let out = lilith(&[
            "new",
            name,
            "--dir",
            d,
            "--json",
            "--no-git",
            "--plugins",
            all,
        ]);
        let err = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "lilith new {name}: {err}");
        let rs: Vec<_> = files(&dir)
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == "rs"))
            .collect();
        assert!(rs.iter().any(|p| p.ends_with("apps/server/src/load.rs")));
        let fmt = Command::new("rustfmt")
            .args(["--check", "--edition", "2021"])
            .args(&rs)
            .current_dir(&dir)
            .output()
            .expect("rustfmt");
        let diff = String::from_utf8_lossy(&fmt.stdout);
        let why = String::from_utf8_lossy(&fmt.stderr);
        assert!(fmt.status.success(), "{name}: fmt diff:\n{diff}\n{why}");
    }
}
