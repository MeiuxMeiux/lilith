//! BETA-NEW-01 factory proof: `lilith new demo --profile site` in a temp dir -> the generated
//! repo's own `just ci` -> boot its server on a free 127.0.0.1 port -> GET / = 200 -> setup
//! link printed -> stopped; DOGFOOD-06: seed first, then an edited page makes `seed` exit 1
//! naming it and `seed --update` puts the new text on GET /; W4-06b: mobile Lighthouse >= 90 on
//! that page (SKIP line without Chrome). Offline only (CARGO_NET_OFFLINE): a step that needs the network
//! is named and skipped. On failure the temp dir stays (path printed). `just beta-factory`.
mod e2e_site;
use e2e_site::{boot, boot_with, du, network_need, seed, step, Keep};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

#[test]
#[ignore = "builds a whole generated product (minutes, GBs); run via `just beta-factory`"]
fn site_profile_builds_passes_ci_and_boots() {
    let t0 = Instant::now();
    let keep = Keep(Some(tempfile::tempdir().expect("tempdir")));
    let root: PathBuf = keep.0.as_ref().expect("dir").path().to_path_buf();
    eprintln!("beta-factory: temp dir {}", root.display());
    let (dir, target) = (root.join("demo"), root.join("target"));
    let t = Instant::now();
    let d = dir.to_str().expect("utf8");
    let new = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(["new", "demo", "--dir", d, "--profile", "site", "--no-git"])
        .output()
        .expect("lilith new");
    assert!(
        new.status.success(),
        "{}",
        String::from_utf8_lossy(&new.stdout)
    );
    // the server links lilith live; this checkout's lock pins the same versions (offline)
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    std::fs::copy(lock, dir.join("Cargo.lock")).expect("lock");
    step("lilith new demo --profile site", t);
    let t = Instant::now();
    let ci = Command::new("just")
        .arg("ci")
        .env("CARGO_TARGET_DIR", &target)
        .env("CARGO_NET_OFFLINE", "true")
        .current_dir(&dir)
        .output()
        .expect("just");
    let log = String::from_utf8_lossy(&ci.stdout) + String::from_utf8_lossy(&ci.stderr);
    if !ci.status.success() {
        if let Some(need) = network_need(&log) {
            eprintln!("beta-factory: SKIP at `just ci`: needs the network: {need}");
            return;
        }
        let tail: Vec<&str> = log.lines().rev().take(60).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        panic!("generated `just ci` failed:\n{}", tail.join("\n"));
    }
    step("generated just ci", t);
    let t = Instant::now();
    let (ok, log) = seed(&dir, &target, false);
    assert!(ok && log.contains("1 added"), "{log}");
    boot(&dir, &target, "Welcome to Demo.");
    step("seed + boot + GET / 200 + setup link + stop", t);
    let t = Instant::now();
    let home = dir.join("site/pages/home.toml");
    let page = std::fs::read_to_string(&home).expect("home.toml");
    std::fs::write(&home, page.replace("Welcome to", "Welcome back to")).expect("edit");
    let (ok, log) = seed(&dir, &target, false);
    assert!(
        !ok && log.contains("1 conflicts") && log.contains("home: changed"),
        "{log}"
    );
    let (ok, log) = seed(&dir, &target, true);
    assert!(ok && log.contains("1 revised, 0 conflicts"), "{log}");
    boot_with(
        &dir,
        &target,
        "Welcome back to Demo.",
        e2e_site::lighthouse::gate,
    );
    step(
        "edit -> seed --update -> GET / new text + Lighthouse >= 90",
        t,
    );
    let size = du(&target) as f64 / (1u64 << 30) as f64;
    let wall = t0.elapsed().as_secs_f64();
    eprintln!("beta-factory: PASS wall {wall:.0}s, target dir {size:.2} GiB");
}
