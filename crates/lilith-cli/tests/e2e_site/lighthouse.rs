//! W4-06b: mobile Lighthouse (floor 90 per category) on the booted generated site, through
//! `lilith doctor web --lighthouse` (nb, one lock, prlimit --core=1). Optional: no
//! tools/lighthouse/node_modules, or lilith's own Chrome lookup finding none (no CHROME_PATH,
//! no Playwright headless shell), prints one SKIP line instead of failing.
use std::path::Path;
use std::process::Command;

/// Lighthouse mobile >= 90 on `/` at `addr`, or a SKIP line.
pub fn gate(addr: &str) {
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/lighthouse/node_modules");
    if !tools.is_dir() {
        eprintln!("beta-factory: SKIP lighthouse: no {}", tools.display());
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(["doctor", "web", "--lighthouse", &format!("http://{addr}")])
        .args(["--page", "/", "--floor", "90"])
        .output()
        .expect("lilith doctor web --lighthouse");
    let report = String::from_utf8_lossy(&out.stdout);
    let no_chrome = std::env::var_os("CHROME_PATH").is_none() && report.contains("ms-playwright");
    if !out.status.success() && no_chrome {
        eprintln!(
            "beta-factory: SKIP lighthouse: no Chrome: {}",
            report.trim()
        );
        return;
    }
    assert!(
        out.status.success(),
        "lighthouse gate (mobile >= 90) failed:\n{report}"
    );
    eprintln!("beta-factory: lighthouse {}", report.trim());
}
