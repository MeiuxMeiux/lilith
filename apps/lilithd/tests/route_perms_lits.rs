//! W3-04c: perms passed to live checks (`can( authorize( role_with( can_on( rbac_can( allowed(`
//! in crates/apps/plugins src, tests skipped) are registered. 3rd arg: literal or UPPER const (same
//! file, else the `use`d crate, else same crate, else every same-named const); lower-case = runtime.
use crate::rig;
mod route_perms_kit;
use route_perms_kit::{code, consts, quoted, third};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const CALLS: &str = "can authorize role_with can_on rbac_can allowed";
/// Dirs or files compiled only behind a lilithd feature (perms register with its plugin): skipped
/// ONLY with that feature off; on, scanned as usual. The REL-01b gate also runs `--features releases`.
const ART: &str = "apps/lilithd/src/wire/genart_mount.rs"; // G9-MOUNT, a file
const FEATURE_DIRS: [(&str, bool); 2] = [
    ("apps/lilithd/src/releases", cfg!(feature = "releases")),
    (ART, cfg!(feature = "genart")),
];

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let rd = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let off = |p: &PathBuf| FEATURE_DIRS.iter().any(|(d, on)| !on && p.ends_with(d));
    for p in rd.map(|e| e.path()).filter(|p| !off(p)) {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            rs_files(&p, out);
        } else if name.ends_with(".rs") && !name.starts_with("tests") && name != "test.rs" {
            out.push(p);
        }
    }
}

/// Every resolved perm, with where it was passed.
fn scan() -> BTreeMap<String, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    let fresh = FEATURE_DIRS.iter().all(|(d, _)| root.join(d).exists());
    assert!(fresh, "stale FEATURE_DIRS row");
    for top in ["crates", "apps", "plugins"] {
        for d in std::fs::read_dir(root.join(top)).unwrap().flatten() {
            rs_files(&d.path().join("src"), &mut files);
        }
    }
    let read = |f: PathBuf| (f.clone(), code(&std::fs::read_to_string(&f).unwrap()));
    let srcs: Vec<_> = files.into_iter().map(read).collect();
    let n = root.components().count() + 1; // root/<crates|apps|plugins>/<crate>/src/..
    let dir = |f: &Path| f.iter().nth(n).map(|c| c.to_string_lossy().into_owned());
    let mut all: BTreeMap<String, BTreeMap<_, BTreeSet<String>>> = BTreeMap::new();
    for (f, s) in &srcs {
        for (k, v) in consts(s) {
            let by = all.entry(k).or_default();
            by.entry(dir(f)).or_default().insert(v);
        }
    }
    let mut out = BTreeMap::new();
    for (f, s) in &srcs {
        let local = consts(s);
        for (i, _) in s.match_indices('(') {
            let start = s[..i].rfind(|c: char| !(c.is_alphanumeric() || c == '_'));
            let start = start.map_or(0, |j| j + 1);
            let before = s[..start].trim_end();
            let other = !CALLS.split(' ').any(|c| c == &s[start..i]);
            if other || before.ends_with('.') || before.ends_with("fn") {
                continue;
            }
            let Some(arg) = third(s, i) else { continue };
            let name = arg.rsplit("::").next().unwrap_or("");
            let vals: BTreeSet<String> = if arg.starts_with('"') {
                quoted(&arg).into_iter().collect()
            } else if name.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
                let hits = all.get(name);
                let hits = hits.unwrap_or_else(|| panic!("{f:?}: const {name} not found"));
                let near = local.get(name).map(|v| BTreeSet::from([v.clone()]));
                let is_use = |l: &&str| l.starts_with("use ") && l.contains(name);
                let used = s.lines().find(is_use);
                let dep = used.and_then(|l| l[4..].split("::").next()); // crate dir of the `use`
                let dep = dep.map(|c| c.trim_start_matches("lilith_plugin_").replace('_', "-"));
                let near = near.or_else(|| dep.and_then(|d| hits.get(&Some(d))).cloned());
                near.or_else(|| hits.get(&dir(f)).cloned())
                    .unwrap_or_else(|| hits.values().flatten().cloned().collect())
            } else {
                continue;
            };
            let at = format!("{} ({arg})", f.display());
            out.extend(vals.into_iter().map(|v| (v, at.clone())));
        }
    }
    out
}

#[test]
fn every_checked_perm_literal_is_registered() {
    let found = scan();
    let must = "users.manage settings.edit anansi.moderate roles.assign community.moderate";
    for p in must.split(' ') {
        assert!(found.contains_key(p), "scanner missed {p}: {found:?}");
    }
    let (rel, art) = (cfg!(feature = "releases"), cfg!(feature = "genart"));
    for (perm, on) in [("releases.manage", rel), ("genart.use", art)] {
        assert_eq!(found.contains_key(perm), on, "{perm} scanned iff on");
    }
    let r = rig::rig();
    r.enable_all(); // W5-08z: plugin `[[permissions]]` register on enable
    let q = "SELECT EXISTS (SELECT 1 FROM rbac_permissions WHERE id = ?1 AND active = 1)";
    let store = &r.booted.state.store;
    for (perm, at) in &found {
        let ok = store.read(|c| Ok(c.one::<(bool,)>(q, [perm])?.0)).unwrap();
        assert!(ok, "{at}: {perm} is not a registered active permission");
    }
}
