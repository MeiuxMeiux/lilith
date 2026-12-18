//! BETA-NEW-02 compile proof: `lilith new --profile desktop` in a temp dir, then
//! `cargo generate-lockfile --offline` + `cargo check --offline --locked` inside the generated
//! apps/desktop/src-tauri (its own workspace). Needs >= 6 GB available RAM; offline only: a
//! missing crate prints a SKIP line naming it (no downloads). AppImage bundle only when
//! `cargo tauri` is already installed, else SKIP. Runs inside the `just beta-factory` nb slot.
mod e2e_site;
use e2e_site::{du, network_need, step, Keep};
use std::path::Path;
use std::process::Command;
use std::time::Instant;

fn avail_gb() -> u64 {
    let m = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kb = m.lines().find(|l| l.starts_with("MemAvailable:"));
    let kb = kb.and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok());
    kb.unwrap_or(0) / 1_048_576
}

/// Run cargo `args` in `dir`; Err(skip reason) when offline resolution needs the network.
fn cargo(dir: &Path, target: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new(env!("CARGO"))
        .args(args)
        .env("CARGO_TARGET_DIR", target)
        .env("CARGO_NET_OFFLINE", "true")
        .current_dir(dir)
        .output()
        .expect("cargo");
    let log = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    if out.status.success() {
        return Ok(());
    }
    if let Some(need) = network_need(&log) {
        let why = log.lines().find(|l| l.starts_with("error:"));
        return Err(format!("needs the network: {}", why.unwrap_or(need).trim()));
    }
    let tail: Vec<&str> = log.lines().rev().take(60).collect();
    let tail: Vec<&str> = tail.into_iter().rev().collect();
    panic!("cargo {args:?} failed:\n{}", tail.join("\n"));
}

#[test]
#[ignore = "compiles a generated Tauri app (minutes, GBs); run via `just beta-factory`"]
fn desktop_profile_compiles() {
    let gb = avail_gb();
    if gb < 6 {
        eprintln!("beta-factory: SKIP desktop compile: {gb} GB available RAM < 6");
        return;
    }
    let keep = Keep(Some(tempfile::tempdir().expect("tempdir")));
    let root = keep.0.as_ref().expect("dir").path().to_path_buf();
    eprintln!("beta-factory: desktop temp dir {}", root.display());
    let (dir, target) = (root.join("nocturne"), root.join("target"));
    let t = Instant::now();
    let d = dir.to_str().expect("utf8");
    let new = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args([
            "new",
            "nocturne",
            "--dir",
            d,
            "--profile",
            "desktop",
            "--no-git",
        ])
        .output()
        .expect("lilith new");
    let out = String::from_utf8_lossy(&new.stdout);
    assert!(new.status.success(), "{out}");
    step("lilith new nocturne --profile desktop", t);
    let app = dir.join("apps/desktop/src-tauri");
    // The README's owner step (`cargo tauri icon <png>` before the first build), played
    // with placeholder RGBA PNGs at the paths bundle.icon names (Linux reads only the PNGs).
    let icons = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/client/brand/icons/"
    );
    std::fs::create_dir_all(app.join("icons")).expect("icons dir");
    for (from, to) in [
        ("icon-32.png", "32x32.png"),
        ("icon-128.png", "128x128.png"),
        ("icon-256.png", "128x128@2x.png"),
    ] {
        let to = app.join("icons").join(to);
        std::fs::copy(format!("{icons}{from}"), to).expect("placeholder icon");
    }
    let t = Instant::now();
    let run = cargo(&app, &target, &["generate-lockfile", "--offline"])
        .and_then(|_| cargo(&app, &target, &["check", "--offline", "--locked", "-j4"]));
    if let Err(why) = run {
        eprintln!("beta-factory: SKIP desktop cargo check: {why}");
        return;
    }
    step("desktop cargo check --offline --locked", t);
    let mb = du(&target) / 1_048_576;
    eprintln!("beta-factory: desktop target size {mb} MB");
    let tauri_cli = Command::new(env!("CARGO"))
        .args(["tauri", "--version"])
        .output();
    if !tauri_cli.is_ok_and(|o| o.status.success()) {
        eprintln!("beta-factory: SKIP AppImage bundle: `cargo tauri` not installed (no downloads)");
        return;
    }
    // The README owner step in full before bundling: `cargo tauri icon` writes every
    // bundle.icon path (the bundler resolves .icns/.ico on Linux too). Offline.
    let png = format!("{icons}icon-256.png");
    if let Err(why) = cargo(&app, &target, &["tauri", "icon", &png, "-o", "icons"]) {
        eprintln!("beta-factory: SKIP AppImage bundle: {why}");
        return;
    }
    let t = Instant::now();
    let args = [
        "tauri",
        "build",
        "--bundles",
        "appimage",
        "--",
        "--offline",
        "--locked",
    ];
    if let Err(why) = cargo(&app, &target, &args) {
        eprintln!("beta-factory: SKIP AppImage bundle: {why}");
        return;
    }
    step("desktop AppImage bundle", t);
}
