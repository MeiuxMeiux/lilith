//! `lilith doctor prod [--config lilith.toml] [--json]` (REL-17): is this instance fit to
//! serve the public? https origin (no dev origin), data dir 0700, disk headroom, a backup
//! younger than 26 h, the last restore drill green, the audit chain intact, the desktop
//! updater keyed or declared off, no secret-looking env var. Same rows and envelope as
//! `lilith doctor`: any fail exits 5. Read-only: the database opens `mode=ro`, env values
//! are never read or printed (names only), the vault is never touched.

use super::prod_facts::{Facts, Updater};
use super::Check;
use lilith_kernel::audit::Verdict;

/// A backup older than this fails (a daily job plus two hours of slack).
pub const BACKUP_MAX_MS: u64 = 26 * 3600 * 1000;

/// The prod rows from gathered facts (pure: tests feed facts directly).
pub fn checks(f: &Facts) -> Vec<Check> {
    vec![
        origin(f.domain.as_deref()),
        backup(&f.backup_age_ms),
        drill(&f.drill),
        audit(&f.audit),
        updater(&f.updater),
        env(&f.secret_env),
    ]
}

fn origin(domain: Option<&str>) -> Check {
    let ok = |d: &str| {
        d.contains('.')
            && !d.contains(['/', ':', ' '])
            && d != "localhost"
            && !d.ends_with(".localhost")
    };
    match domain {
        Some(d) if ok(d) => Check::pass("prod.origin", format!("https://{d} (no dev origin)")),
        Some(d) => Check::fail(
            "prod.origin",
            format!("domain {d:?} is not a public host name"),
            "set domain = \"nocturne.example\" (host only, no scheme) in lilith.toml",
        ),
        None => Check::fail(
            "prod.origin",
            "no domain: lilithd serves the dev origin http://localhost",
            "set domain = \"nocturne.example\" in lilith.toml",
        ),
    }
}

fn backup(age: &Result<Option<u64>, String>) -> Check {
    let fix = "run a backup from Admin > Backups (or check its schedule), then doctor prod again";
    match age {
        Ok(Some(ms)) if *ms <= BACKUP_MAX_MS => Check::pass(
            "prod.backup",
            format!("newest good backup {} h old", ms / 3_600_000),
        ),
        Ok(Some(ms)) => Check::fail(
            "prod.backup",
            format!("newest good backup {} h old (> 26 h)", ms / 3_600_000),
            fix,
        ),
        Ok(None) => Check::fail("prod.backup", "no good backup yet", fix),
        Err(e) => Check::fail(
            "prod.backup",
            format!("cannot read backups: {e}"),
            "enable the backups plugin",
        ),
    }
}

fn drill(last: &Result<Option<String>, String>) -> Check {
    let fix = "run a restore drill from Admin > Backups (it restores into a NEW file)";
    match last {
        Ok(Some(s)) if s == "drill_ok" => Check::pass("prod.drill", "last restore drill green"),
        Ok(Some(s)) => Check::fail("prod.drill", format!("last restore drill: {s}"), fix),
        Ok(None) => Check::fail("prod.drill", "no restore drill yet", fix),
        Err(e) => Check::fail(
            "prod.drill",
            format!("cannot read drills: {e}"),
            "enable the backups plugin",
        ),
    }
}

fn audit(v: &Result<Verdict, String>) -> Check {
    match v {
        Ok(Verdict::Intact { rows, .. }) => Check::pass("prod.audit", format!("audit chain intact ({rows} rows)")),
        Ok(Verdict::Broken { seq, reason }) => Check::fail("prod.audit", format!("audit chain broken at seq {seq}: {reason}"),
            "stop and investigate: lilith audit verify --data <dir> names the row; never rewrite the log"),
        Err(e) => Check::fail("prod.audit", format!("cannot verify the audit chain: {e}"), "pass --config <the instance lilith.toml>"),
    }
}

fn updater(u: &Updater) -> Check {
    let id = "prod.updater";
    match u {
        Updater::NoDesktop => Check::pass(id, "no desktop app: nothing to update"),
        Updater::Off => Check::pass(id, "desktop updates declared off"),
        Updater::Keyed => Check::pass(id, "desktop updater has a public key"),
        Updater::Placeholder => Check::fail(id, "desktop updater is active with a placeholder key",
            "the owner pastes the updater PUBLIC key into tauri.conf.json, or sets plugins.updater.active = false"),
        Updater::Unreadable(e) => Check::fail(id, format!("tauri.conf.json: {e}"), "fix apps/desktop/src-tauri/tauri.conf.json"),
    }
}

fn env(names: &[String]) -> Check {
    match names {
        [] => Check::pass("prod.env", "no secret-looking env var"),
        n => Check::fail(
            "prod.env",
            format!("secret-looking env var(s): {}", n.join(", ")),
            "unset them in the unit; keys enter only through the GUI vault",
        ),
    }
}
