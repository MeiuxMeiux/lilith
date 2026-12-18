//! BETA-APP-02: the client bundle lands only at the chosen temp path, never leaks a
//! planted secret, a cancelled dialog writes nothing, the scratch profile is the only
//! profile touched (and is unchanged by a save).
//! The std + serde_json guard on the included doctor sources: diagnostics_deps_tests.rs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::app_id::ID;
use crate::diagnostics::{self, save, tar, Saved, MEMBERS};

const PLANTED: [&str; 5] = [
    "PLANTEDtok3n",
    "PLANTEDbearer",
    "planted.owner@nocturne.example",
    "0123456789abcdef0123456789abcdef01234567",
    "PLANTEDpass",
];

/// Every file under `root` with its bytes (the profile guard's "tree hash").
fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            match p.is_dir() {
                true => stack.push(p),
                false => {
                    let bytes = std::fs::read(&p).unwrap();
                    out.insert(p.strip_prefix(root).unwrap().to_path_buf(), bytes);
                }
            }
        }
    }
    out
}

/// A runtime on a scratch profile (a TempDir, never the real app data folder) whose
/// log holds every planted secret.
fn planted_runtime(tmp: &Path) -> meiux_shell::services::Runtime {
    let profile = tmp.join("profile").join(ID.log_tag);
    let rt = meiux_shell::services::Runtime::start(&crate::SERVICES, &profile, ID.product, "0.0.1");
    rt.log(&format!("sync token={} ok", PLANTED[0]));
    rt.log(&format!("Authorization: Bearer {}", PLANTED[1]));
    rt.log(&format!("invite sent to {}", PLANTED[2]));
    rt.log(&format!("vault fingerprint {}", PLANTED[3]));
    rt.log(&format!("password: {}", PLANTED[4]));
    rt
}

fn assert_clean(bytes: &[u8]) {
    let all = String::from_utf8_lossy(bytes);
    for s in PLANTED {
        assert!(!all.contains(s), "{s} leaked into the bundle: {all}");
    }
}

#[test]
fn the_bundle_lands_at_the_chosen_path_only_and_leaks_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let rt = planted_runtime(tmp.path());
    let profile_before = tree(&tmp.path().join("profile"));
    let out = tmp.path().join("picked");
    std::fs::create_dir(&out).unwrap();
    let chosen = out.join(diagnostics::default_name(7));
    let members = diagnostics::members(ID.product, "0.0.1", &rt.support_bundle().unwrap());
    assert_eq!(
        save(Some(&chosen), &members, 7),
        Ok(Saved::Wrote(chosen.clone()))
    );
    // Exactly one new file, the chosen one; the profile is byte-for-byte unchanged.
    let written: Vec<_> = tree(&out).into_keys().collect();
    assert_eq!(written, [PathBuf::from("lilith-diagnostics-7.tar")]);
    assert_eq!(tree(&tmp.path().join("profile")), profile_before);
    let bytes = std::fs::read(&chosen).unwrap();
    let names: Vec<_> = tar::members(&bytes).into_iter().map(|m| m.0).collect();
    assert_eq!(names, MEMBERS);
    assert_clean(&bytes);
    let support = &tar::members(&bytes)[1].1;
    let v: serde_json::Value = serde_json::from_slice(support).expect("support.json is JSON");
    assert!(v.is_object(), "{v}");
    // An existing file is never replaced: a typed error, the first archive kept.
    let again = save(Some(&chosen), &members, 8).unwrap_err();
    assert_eq!(again.code, "exists");
    assert_eq!(std::fs::read(&chosen).unwrap(), bytes);
}

#[test]
fn doctors_pass_redacts_a_raw_report_on_its_own() {
    // Bypass the shell's redactor: the client bundle's own pass must still hold.
    let raw = format!(
        "{{\"token\":\"{}\",\"log\":[\"Bearer {}\",\"mail {}\",\"fp {}\",\"password={}\"]}}",
        PLANTED[0], PLANTED[1], PLANTED[2], PLANTED[3], PLANTED[4]
    );
    // Non-JSON: one log entry per line (doctor's pass is line and word based).
    let lines = format!(
        "token={}\nAuthorization: Bearer {}\nmail {}\nfp {}\npassword: {}\n",
        PLANTED[0], PLANTED[1], PLANTED[2], PLANTED[3], PLANTED[4]
    );
    // SEC-REDACT-KV: a secret in the KEY half of key=value, no spaces in the token.
    let kv = format!("log {}\",\"password={}\n", PLANTED[3], PLANTED[4]);
    for report in [raw, lines, kv] {
        let members = diagnostics::members(ID.product, "0.0.1", &report);
        assert_clean(&tar::build(&members, 1));
    }
}

#[test]
fn a_cancel_writes_nothing_and_a_missing_folder_is_typed() {
    let tmp = tempfile::tempdir().unwrap();
    let members = diagnostics::members(ID.product, "0.0.1", "{}");
    assert_eq!(save(None, &members, 1), Ok(Saved::Cancelled));
    assert!(tree(tmp.path()).is_empty());
    let bad = tmp.path().join("no-such-dir").join("x.tar");
    let e = save(Some(&bad), &members, 1).unwrap_err();
    assert_eq!(e.to_json()["code"], "write_failed");
}
