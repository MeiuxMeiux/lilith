//! HEARTH-06: the wizard's step 0 "is this computer ready?" list, as typed JSON rows
//! (`id`, `status` pass|warn|fail, `detail`, `fix`). Same row shape as `lilith doctor`;
//! these four are the ones a running lilithd can answer about itself, with no outbound
//! call. WebView2 is checked tray-side. Each check is a pure function of its input.

use std::net::SocketAddr;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// Free-space floors for the data folder (database, media, backups).
pub const DISK_FAIL: u64 = 1 << 30;
pub const DISK_WARN: u64 = 5 << 30;
/// 2026-12-01 UTC: a clock before this build's month is wrong (passkeys, certificates).
pub const CLOCK_FLOOR: u64 = 1_796_083_200;

/// One doctor row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub id: &'static str,
    pub status: &'static str,
    pub detail: String,
    pub fix: Option<String>,
}

fn row(id: &'static str, status: &'static str, detail: String, fix: Option<&str>) -> Row {
    let fix = fix.map(str::to_string);
    Row {
        id,
        status,
        detail,
        fix,
    }
}

fn pass(id: &'static str, detail: String) -> Row {
    row(id, "pass", detail, None)
}

fn not(id: &'static str, status: &'static str, detail: String, fix: &str) -> Row {
    row(id, status, detail, Some(fix))
}

/// The address lilithd listens on: loopback passes; any other bind warns (the wizard
/// still only answers this computer); unparseable fails.
pub fn port(listen: &str) -> Row {
    let id = "port";
    match listen.parse::<SocketAddr>() {
        Ok(a) if a.ip().is_loopback() => pass(id, format!("this computer only, port {}", a.port())),
        Ok(a) => {
            let detail = format!("listening on {a}: other devices on your network can reach it");
            not(
                id,
                "warn",
                detail,
                "for a home install keep the default 127.0.0.1 address",
            )
        }
        Err(_) => {
            let detail = format!("cannot read the address {listen:?}");
            not(
                id,
                "fail",
                detail,
                "use host:port, for example 127.0.0.1:8787",
            )
        }
    }
}

/// Free bytes where the data folder lives (`None` = could not measure).
pub fn disk(free: Option<u64>) -> Row {
    let id = "disk";
    let Some(b) = free else {
        let fix = "keep a few GB free for the site and its backups";
        return not(id, "warn", "could not measure free space".into(), fix);
    };
    let gb = b as f64 / (1u64 << 30) as f64;
    let detail = format!("{gb:.1} GB free for the data folder");
    match b {
        b if b < DISK_FAIL => not(id, "fail", detail, "free at least 1 GB before you continue"),
        b if b < DISK_WARN => not(
            id,
            "warn",
            detail,
            "5 GB or more leaves room for media and backups",
        ),
        _ => pass(id, detail),
    }
}

/// The data folder exists, is a folder, and is not read-only.
pub fn data_dir(dir: &Path) -> Row {
    let (id, shown) = ("data_dir", dir.display());
    let what = match std::fs::metadata(dir) {
        Ok(m) if m.is_dir() && !m.permissions().readonly() => {
            return pass(id, format!("{shown} is writable"));
        }
        Ok(m) if m.is_dir() => "read-only",
        Ok(_) => "not a folder",
        Err(_) => "missing",
    };
    not(
        id,
        "fail",
        format!("{shown} is {what}"),
        "pick a folder you own",
    )
}

/// Seconds since the epoch: before [`CLOCK_FLOOR`] or 20+ years past it fails.
pub fn clock(now: u64) -> Row {
    let id = "clock";
    let late = CLOCK_FLOOR + 20 * 365 * 86_400;
    if (CLOCK_FLOOR..late).contains(&now) {
        return pass(id, "the date looks right".into());
    }
    let detail = "this computer's date is wrong: passkeys and secure sites need it right";
    let fix = "set the date and time automatically in your system settings";
    not(id, "fail", detail.into(), fix)
}

#[cfg(unix)]
fn free_bytes(dir: &Path) -> Option<u64> {
    let s = rustix::fs::statvfs(dir).ok()?;
    Some(s.f_bavail.saturating_mul(s.f_frsize))
}

/// Windows free space lands with HEARTH-10 (built and tried there); until then: warn.
#[cfg(not(unix))]
fn free_bytes(_: &Path) -> Option<u64> {
    None
}

/// Every row for this machine, in wizard order.
pub fn rows(listen: &str, data: &Path) -> Vec<Row> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    vec![
        port(listen),
        disk(free_bytes(data)),
        data_dir(data),
        clock(now),
    ]
}
