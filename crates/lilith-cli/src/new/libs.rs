//! Lilith library feature sets per crate organ (W1-41, live since W3-01). This table is the
//! one source of truth: each crate organ's Cargo.toml gets a live `[dependencies]` block
//! from it (`{{libs_<organ>}}`, filled by render.rs), so lean organs pick lean features.
//! Deps are `path`s to the lilith checkout recorded at generation (relative when the product
//! shares a parent tree with it), or `git` + `tag` with `--lilith-git` (link.rs, REL-14).
//! tests/new_libs.rs + new_profiles.rs read `cargo tree` per profile.

use std::path::{Path, PathBuf};

/// `None` = default features (the full host); `Some(f)` = `default-features = false` + `f`.
pub type Features = Option<&'static [&'static str]>;

/// (lilith crate, its dir under the checkout, features).
pub type Dep = (&'static str, &'static str, Features);

const K: Dep = ("lilith-kernel", "crates/lilith-kernel", Some(&[]));
const S: Dep = ("lilith-sdk", "crates/lilith-sdk", Some(&[]));

/// (crate organ, deps). Crates not listed are not needed.
pub const LIBS: &[(&str, &[Dep])] = &[
    // std + toml/serde only: config, events, Manifest, grants. No SQLite, web or async.
    ("cli", &[K, S]),
    // + audit chain, durable jobs, rate-limit primitives over SQLite. Still no web or async.
    (
        "daemon",
        &[
            ("lilith-kernel", "crates/lilith-kernel", Some(&["store"])),
            S,
        ],
    ),
    // the full host, named: kernel http/plugins/packs/MCP, sdk registry + routes + store,
    // lilithd's boot + router and content's site import (BETA-NEW-01: it serves and seeds).
    // lilithd lean (host features): product plugin features add `lilithd/<id>` (plugins.rs).
    (
        "server",
        &[
            ("lilith-kernel", "crates/lilith-kernel", Some(&["server"])),
            ("lilith-sdk", "crates/lilith-sdk", Some(&["host"])),
            ("lilithd", "apps/lilithd", Some(super::plugins::HOST)),
            ("lilith-plugin-content", "plugins/content", None),
        ],
    ),
];

/// The lilith checkout this binary was built from (crates/lilith-cli/../..).
pub fn source_root() -> PathBuf {
    absolute(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

/// `--lilith-path` (default: [`source_root`]) checked to be a lilith checkout, absolute.
pub fn checkout(p: Option<PathBuf>) -> Result<PathBuf, String> {
    let p = p.map(|p| absolute(&p)).unwrap_or_else(source_root);
    let ok = ["lilith-sdk", "lilith-kernel"]
        .iter()
        .all(|k| p.join("crates").join(k).join("Cargo.toml").is_file());
    match ok {
        true => Ok(p),
        false => Err(format!(
            "{} is not a lilith checkout (no crates/lilith-sdk); pass --lilith-path",
            p.display()
        )),
    }
}

/// `p` made absolute against the cwd: canonical if it (or else its parent) exists.
pub fn absolute(p: &Path) -> PathBuf {
    let p = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let parent = || Some(p.parent()?.canonicalize().ok()?.join(p.file_name()?));
    p.canonicalize().ok().or_else(parent).unwrap_or(p)
}

/// `to` as seen from `from` (both absolute), or None when they share only the root.
pub fn relative(from: &Path, to: &Path) -> Option<PathBuf> {
    let (f, t): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let common = f.iter().zip(&t).take_while(|(a, b)| a == b).count();
    if common <= 1 {
        return None;
    }
    let mut out: PathBuf = f[common..].iter().map(|_| "..").collect();
    out.extend(&t[common..]);
    Some(out)
}

/// One dependency line, `path` being its source part (`path = ..` or `git = .., tag = ..`).
pub fn dep_line(path: &str, (krate, _, f): Dep) -> String {
    match f {
        None => format!("{krate} = {{ {path} }}"),
        Some([]) => format!("{krate} = {{ {path}, default-features = false }}"),
        Some(f) => {
            let list: Vec<String> = f.iter().map(|x| format!("{x:?}")).collect();
            let list = list.join(", ");
            format!("{krate} = {{ {path}, default-features = false, features = [{list}] }}")
        }
    }
}

/// The live `[dependencies]` block of crate organ `organ`, whose Cargo.toml sits in
/// `crate_dir` (absolute), linking lilith as `link` says.
pub fn block(organ: &str, crate_dir: &Path, link: &super::link::Link) -> Option<String> {
    let (_, deps) = LIBS.iter().find(|l| l.0 == organ)?;
    let mut out = String::from("[dependencies]\n");
    for d in deps.iter() {
        out.push_str(&dep_line(&link.source(crate_dir, d.1), *d));
        out.push('\n');
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use crate::new::link::Link;
    use crate::new::organs::{get, ORGANS};
    use std::path::Path;

    #[test]
    fn every_crate_organ_template_carries_its_block() {
        for o in ORGANS.iter().filter(|o| o.member.is_some()) {
            assert!(
                super::LIBS.iter().any(|l| l.0 == o.id),
                "{} no LIBS row",
                o.id
            );
            let cargo = get(o.id)
                .and_then(|g| g.files.iter().find(|f| f.0.ends_with("Cargo.toml")))
                .unwrap_or_else(|| panic!("{} has no Cargo.toml", o.id));
            let key = format!("{{{{libs_{}}}}}", o.id);
            assert!(cargo.1.contains(&key), "{} lacks {key}", o.id);
        }
    }

    #[test]
    fn lines_are_valid_toml_and_relative_beside_the_checkout() {
        let (dir, lilith) = (
            Path::new("/w/nocturne/apps/cli"),
            &Link::Path("/w/lilith".into()),
        );
        for (organ, _) in super::LIBS {
            let text = super::block(organ, dir, lilith).expect("row");
            let v: toml::Table = text.parse().expect("toml");
            let deps = v["dependencies"].as_table().expect("deps");
            assert_eq!(deps.len(), 2 + 2 * usize::from(*organ == "server"));
            let p = deps["lilith-sdk"]["path"].as_str().expect("path");
            assert_eq!(p, "../../../lilith/crates/lilith-sdk");
        }
        let far = super::block("cli", Path::new("/tmp/x/apps/cli"), lilith);
        assert!(far
            .expect("row")
            .contains("\"/w/lilith/crates/lilith-kernel\""));
    }
}
