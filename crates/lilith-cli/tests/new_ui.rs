//! DOGFOOD-01: a generated server product gets `just ui`, which copies the linked lilith
//! checkout's li-admin-shell bundle (entry + chunks/, never size/) into ui-dist, and its
//! server warns on stderr at boot when ui-dist is empty (unit test in the generated main.rs).
mod common;
use common::*;
use std::path::Path;
use std::process::Command;

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
    std::fs::write(p, text).expect("write");
}

/// A fake lilith checkout (what `--lilith-path` checks) with a prebuilt admin bundle.
fn fake_checkout(root: &Path, entry: bool) {
    for k in ["lilith-sdk", "lilith-kernel"] {
        write(&root.join(format!("crates/{k}/Cargo.toml")), "");
    }
    let dist = root.join("ui/admin/shell/dist");
    if entry {
        write(&dist.join("li-admin-shell.js"), "export {};\n");
    }
    write(&dist.join("chunks/panel-a1b2c3.js"), "export {};\n");
    write(&dist.join("size/initial.js"), "budget only\n");
}

#[test]
fn just_ui_copies_the_linked_admin_bundle_and_boot_warns_when_empty() {
    let t = tempfile::tempdir().expect("tempdir");
    let (lp, dir) = (t.path().join("lilith"), t.path().join("nocturne"));
    fake_checkout(&lp, true);
    let (d, l) = (dir.to_str().expect("utf8"), lp.to_str().expect("utf8"));
    let args = ["--profile", "site", "--no-git", "--lilith-path", l];
    let out = lilith(&[&["new", "nocturne", "--dir", d][..], &args].concat());
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let recipe = std::fs::read_to_string(dir.join("ops/just/server.just")).expect("server.just");
    assert!(recipe.contains("\nui build=\"yes\":"), "{recipe}");
    let main = std::fs::read_to_string(dir.join("apps/server/src/main.rs")).expect("main.rs");
    assert!(
        main.contains("nocturne-server: warning: no admin UI in"),
        "{main}"
    );
    assert!(main.contains("eprintln!(\"{w}\")") && main.contains("fn empty_ui_dist_warns"));

    let run = Command::new("just")
        .args(["ui", "no"])
        .current_dir(&dir)
        .output();
    let run = run.expect("just");
    let log = String::from_utf8_lossy(&run.stdout) + String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{log}");
    let ui = dir.join("ui-dist");
    assert!(ui.join("li-admin-shell.js").is_file(), "{log}");
    assert!(ui.join("chunks/panel-a1b2c3.js").is_file(), "{log}");
    assert!(!ui.join("size").exists() && !ui.join("initial.js").exists());
}

#[test]
fn just_ui_without_a_bundle_fails_and_names_the_fix() {
    let t = tempfile::tempdir().expect("tempdir");
    let (lp, dir) = (t.path().join("lilith"), t.path().join("nocturne"));
    fake_checkout(&lp, false);
    let (d, l) = (dir.to_str().expect("utf8"), lp.to_str().expect("utf8"));
    let args = [
        "new",
        "nocturne",
        "--dir",
        d,
        "--profile",
        "site",
        "--no-git",
    ];
    assert!(lilith(&[&args[..], &["--lilith-path", l]].concat())
        .status
        .success());
    let run = Command::new("just")
        .args(["ui", "no"])
        .current_dir(&dir)
        .output();
    let run = run.expect("just");
    assert!(!run.status.success());
    let err = String::from_utf8_lossy(&run.stderr);
    assert!(
        err.contains("no admin bundle") && err.contains("just ui"),
        "{err}"
    );
    assert!(!dir.join("ui-dist").exists());
}
