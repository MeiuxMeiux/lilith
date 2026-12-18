//! Doctor with fake probes only: no real system probing. The golden lives beside the
//! CLI goldens (tests/golden/doctor_mix.json); `LILITH_BLESS=1` rewrites it.

use super::fake::Fake;
use super::probe::{Probe, Real};
use super::*;
use std::path::Path;

fn ctx() -> Ctx {
    Ctx {
        repo: PathBuf::from("/nocturne"),
        data_dir: Some(PathBuf::from("/nocturne/data")),
        targets: vec![
            "web".into(),
            "desktop".into(),
            "wasm32-unknown-unknown".into(),
        ],
        budgets: Some(vec![
            ("art", 0.0),
            ("mail", 2.5),
            ("ci", 0.0),
            ("bucket", 0.0),
        ]),
        config: Some(Check::pass("config", "/nocturne/lilith.toml parsed")),
    }
}

#[test]
fn mixed_checks_match_golden_and_every_non_pass_has_a_fix() {
    let fake = Fake::default();
    let checks = run(&fake, &ctx());
    for s in ["pass", "warn", "fail"] {
        assert!(checks.iter().any(|c| c.status == s), "no {s} in the mix");
    }
    for c in &checks {
        assert_eq!(c.fix.is_some(), c.status != "pass", "{c:?}");
    }
    let r = result(&checks);
    assert!(matches!(&r, Err(f) if f.exit == Exit::Guard && f.data.is_some()));
    let env = crate::contract::envelope("doctor", &r);
    let got = serde_json::to_string_pretty(&env).expect("json") + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/doctor_mix.json");
    if std::env::var_os("LILITH_BLESS").is_some() {
        std::fs::write(&path, &got).expect("bless");
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(got, want, "doctor_mix differs; LILITH_BLESS=1 to accept");
}

#[test]
fn all_pass_exits_ok_and_zero_caps_are_info_not_raised() {
    let checks = run(
        &Fake {
            all_pass: true,
            ..Fake::default()
        },
        &ctx(),
    );
    assert!(checks.iter().all(|c| c.status == "pass"), "{checks:?}");
    let b = checks.iter().find(|c| c.id == "budgets").expect("budgets");
    assert!(b.detail.contains("art $0 (info") && b.detail.contains("mail $2.5"));
    assert!(result(&checks).is_ok());
}

#[test]
fn vault_master_is_only_ever_stat_ed() {
    let fake = Fake::default();
    run(&fake, &ctx());
    let calls = fake.calls.borrow();
    let touching: Vec<&String> = calls
        .iter()
        .filter(|c| c.contains("vault.master"))
        .collect();
    assert_eq!(touching, ["mode /nocturne/data/vault.master"]);
}

#[cfg(unix)]
#[test]
fn real_mode_stats_an_unreadable_master_without_opening_it() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().expect("tempdir");
    let m = t.path().join("vault.master");
    std::fs::write(&m, [7u8; 32]).expect("write");
    std::fs::set_permissions(&m, std::fs::Permissions::from_mode(0o000)).expect("chmod");
    let real = Real {
        repo: t.path().into(),
    };
    assert_eq!(real.mode(&m), Some(0));
    assert_eq!(real.mode(&t.path().join("absent")), None);
    let c = ctx_for(t.path());
    let perms = super::data::perms(&real, &c);
    assert_eq!(perms[1].status, "pass", "{perms:?}");
    std::fs::set_permissions(&m, std::fs::Permissions::from_mode(0o600)).expect("chmod back");
}

fn ctx_for(dir: &Path) -> Ctx {
    Ctx {
        repo: dir.into(),
        data_dir: Some(dir.into()),
        ..Ctx::default()
    }
}
