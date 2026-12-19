//! `lilithd [--config lilith.toml] [--listen 127.0.0.1:8787] [--ui DIR] [--web DIR] [--no-safe-mode] [--hearth]`
//! `--hearth` (HEARTH-02, the tray only): with no owner yet, open the wizard gate and print its
//! per-boot token once on stdout as `lilithd: hearth-token <hex>` (never logged).
//! `--web` = the dir holding ui/kit/dist and vendor/ (W6-06b Listen page); default: the config's dir.
//! `lilithd --log-sample` prints the golden log line (W6-03b cross-binary test).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use lilith_kernel::log::{self, Level};
use lilithd::{app_at, boot, ui, BootOptions};

const T: &str = "lilithd";
const USAGE: &str =
    "usage: lilithd [--config F] [--listen ADDR] [--ui DIR] [--web DIR] [--no-safe-mode] [--hearth]";

/// Default UI dist path, relative to the config file's directory.
fn default_ui_dist(config: &Path) -> PathBuf {
    let dir = config.parent().unwrap_or(Path::new("."));
    dir.join("ui/admin/shell/dist")
}

fn args() -> Result<(BootOptions, bool, PathBuf, bool), String> {
    let (mut config, mut listen, mut ui, mut no_safe) = (
        PathBuf::from("lilith.toml"),
        "127.0.0.1:8787".to_string(),
        None,
        false,
    );
    let (mut web, mut hearth) = (None, false);
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--config" => config = PathBuf::from(val()?),
            "--listen" => listen = val()?,
            "--ui" => ui = Some(PathBuf::from(val()?)),
            "--web" => web = Some(PathBuf::from(val()?)),
            "--no-safe-mode" => no_safe = true,
            "--hearth" => hearth = true,
            "-h" | "--help" => return Err(USAGE.into()),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let ui_dist = ui.unwrap_or_else(|| default_ui_dist(&config));
    let web = web.unwrap_or_else(|| config.parent().unwrap_or(Path::new(".")).to_path_buf());
    let o = BootOptions {
        config,
        listen,
        egress_fixtures: None,
        ui_dist,
    };
    Ok((o, no_safe, web, hearth))
}

fn fail(msg: &str, e: impl std::fmt::Display) -> ExitCode {
    log::emit(Level::Error, T, msg, &[("error", &e.to_string())]);
    ExitCode::FAILURE
}

#[tokio::main]
async fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--log-sample") {
        return log::print_sample();
    }
    let (o, no_safe, web, hearth) = match args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("lilithd: {e}");
            return ExitCode::from(2);
        }
    };
    let mut env: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    if no_safe {
        env.push(("LILITH_NO_SAFE_MODE".into(), "1".into()));
    }
    let b = match boot(&o, env) {
        Ok(b) => b,
        Err(e) => return fail("boot failed", e),
    };
    for w in &b.loaded.warnings {
        log::emit(Level::Warn, T, "config warning", &[("warning", w)]);
    }
    if let Some(link) = &b.setup_link {
        // Printed once, to the operator's terminal only; never logged.
        println!("lilithd: no owner yet. Open this link within 30 minutes to register:\n  {link}");
        if hearth {
            match b.wiring.hearth().enable(&o.listen) {
                Ok(Some(t)) => println!("lilithd: hearth-token {t}"),
                Ok(None) => {}
                Err(e) => return fail("hearth gate", e),
            }
        }
    }
    let assets = match ui::Assets::load(&o.ui_dist) {
        Ok(a) => a,
        Err(e) => return fail("admin UI assets", e),
    };
    let listener = match tokio::net::TcpListener::bind(&o.listen).await {
        Ok(l) => l,
        Err(e) => return fail("cannot listen", format!("{}: {e}", o.listen)),
    };
    let kv: [(&str, &dyn log::Value); 2] =
        [("product", &b.loaded.config.name), ("listen", &o.listen)];
    log::emit(Level::Info, T, "serving", &kv);
    let router = app_at(&b, assets, Some(&web));
    let shutdown = lilith_kernel::http::shutdown_signal();
    match lilith_kernel::http::serve(listener, router, shutdown).await {
        Ok(()) => match b.crash.clean() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => fail("crashguard clean record", e),
        },
        Err(e) => fail("server error", e),
    }
}
