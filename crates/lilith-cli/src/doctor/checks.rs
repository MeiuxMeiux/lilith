//! Machine checks: toolchain, tools, desktop libs, rustup targets. Each is one [`Check`];
//! every non-pass carries a fix line.

use super::probe::Probe;
use super::{Check, Ctx};

pub fn toolchain(p: &dyn Probe) -> Check {
    let id = "toolchain";
    let pin = p.toolchain_file().and_then(|t| {
        let table: toml::Table = t.parse().ok()?;
        Some(
            table
                .get("toolchain")?
                .get("channel")?
                .as_str()?
                .to_string(),
        )
    });
    let Some(pin) = pin else {
        return Check::warn(
            id,
            "no channel in rust-toolchain.toml",
            "pin one: [toolchain] channel = \"<version>\"",
        );
    };
    match p.run("rustc", &["--version"]) {
        None => Check::fail(id, "rustc not found", "install rustup: https://rustup.rs"),
        Some(v) if v.split_whitespace().nth(1) == Some(pin.as_str()) => {
            Check::pass(id, format!("rustc {pin} matches rust-toolchain.toml"))
        }
        Some(v) => Check::fail(
            id,
            format!("pinned {pin}, found {v:?}"),
            format!("rustup toolchain install {pin}"),
        ),
    }
}

/// cargo, just and pnpm on PATH.
pub fn tools(p: &dyn Probe) -> Vec<Check> {
    let rows = [
        ("tool.cargo", "cargo", "install rustup: https://rustup.rs"),
        ("tool.just", "just", "cargo install just --locked"),
        ("tool.pnpm", "pnpm", "corepack enable pnpm"),
    ];
    rows.iter()
        .map(|(id, prog, fix)| match p.run(prog, &["--version"]) {
            Some(v) => Check::pass(id, v),
            None => Check::fail(id, format!("{prog} not found on PATH"), *fix),
        })
        .collect()
}

/// Tauri 2 desktop libs via pkg-config (Linux only). Missing is a fail only when the
/// desktop target is configured.
pub fn desktop_libs(p: &dyn Probe, ctx: &Ctx) -> Vec<Check> {
    let rows = [
        ("libs.webkit2gtk", "webkit2gtk-4.1", "libwebkit2gtk-4.1-dev"),
        ("libs.libsoup", "libsoup-3.0", "libsoup-3.0-dev"),
    ];
    let desktop = ctx.targets.iter().any(|t| t == "desktop");
    rows.iter()
        .map(|(id, lib, pkg)| {
            if p.os() != "linux" {
                return Check::pass(id, format!("{} host: pkg-config probe skipped", p.os()));
            }
            match p.run("pkg-config", &["--modversion", lib]) {
                Some(v) => Check::pass(id, format!("{lib} {v}")),
                None => {
                    let detail = format!("{lib} not found by pkg-config");
                    let fix = format!("sudo apt install {pkg} (or your distro's equivalent)");
                    if desktop {
                        Check::fail(id, detail, fix)
                    } else {
                        Check::warn(
                            id,
                            format!("{detail}; only the desktop target needs it"),
                            fix,
                        )
                    }
                }
            }
        })
        .collect()
}

/// Rust triples the configured targets need: `desktop` -> the host triple; a target
/// that already looks like a triple is taken as is; `web` needs none.
pub fn targets(p: &dyn Probe, ctx: &Ctx) -> Check {
    let id = "targets";
    let mut need: Vec<String> = ctx
        .targets
        .iter()
        .filter(|t| t.matches('-').count() >= 2)
        .cloned()
        .collect();
    if ctx.targets.iter().any(|t| t == "desktop") {
        let host = p.run_all("rustc", &["-vV"]).and_then(|v| {
            v.lines()
                .find_map(|l| l.strip_prefix("host: ").map(|h| h.trim().to_string()))
        });
        need.extend(host);
    }
    if need.is_empty() {
        return Check::pass(id, "no rust targets required by the configured targets");
    }
    let Some(installed) = p.run_all("rustup", &["target", "list", "--installed"]) else {
        return Check::fail(id, "rustup not found", "install rustup: https://rustup.rs");
    };
    let have: Vec<&str> = installed.lines().map(str::trim).collect();
    let missing: Vec<&String> = need
        .iter()
        .filter(|t| !have.contains(&t.as_str()))
        .collect();
    if missing.is_empty() {
        return Check::pass(id, format!("installed: {}", need.join(", ")));
    }
    let list: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
    Check::fail(
        id,
        format!("missing rustup targets: {}", list.join(", ")),
        format!("rustup target add {}", list.join(" ")),
    )
}
