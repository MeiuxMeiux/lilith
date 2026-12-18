//! Q13-02b: portable import/export over random folders (hostile front matter, wrong
//! types, random bodies). Import never panics: it adds, or refuses with a reason. The
//! first export is a fixed point: import it into a fresh store and export again, and
//! every file is byte-identical. Exported bodies render safe HTML.
//! Runs unchunked at any N: dropped stores free their pool threads since Q13-02d.
mod common;
mod prop_gen;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use common::port::install;
use lilith_plugin_content::{render, RenderCfg};
use prop_gen::folder::{folder, snapshot};
use prop_gen::json::EMBED_HOST;
use prop_gen::run_div;
use serde_json::Value;

#[test]
fn import_export_is_a_fixed_point_after_one_round() {
    let cfg = RenderCfg {
        embed_hosts: vec![EMBED_HOST.into()],
        ..Default::default()
    };
    let (added, refused) = (AtomicUsize::new(0), AtomicUsize::new(0));
    run_div("portable", 20, |r| {
        let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let (src, one, two) = (
            tmp.path().join("in"),
            tmp.path().join("one"),
            tmp.path().join("two"),
        );
        std::fs::create_dir(&src).unwrap();
        let n = folder(r, &src);
        let a = install();
        let rep = a.port.import(&src).map_err(|e| format!("import: {e}"))?;
        let seen = rep.added.len() + rep.refused.len() + rep.skipped.len() + rep.conflicts.len();
        if seen < n || rep.refused.iter().any(|x| x.reason.is_empty()) {
            return Err(format!("{n} files, report {rep:?}"));
        }
        added.fetch_add(rep.added.len(), Relaxed);
        refused.fetch_add(rep.refused.len(), Relaxed);
        let wrote = a.port.export(&one).map_err(|e| format!("export: {e}"))?;
        if wrote != rep.added.len() {
            return Err(format!("added {} exported {wrote}", rep.added.len()));
        }
        let b = install();
        let rep2 = b.port.import(&one).map_err(|e| format!("re-import: {e}"))?;
        if rep2.added.len() != wrote || !rep2.refused.is_empty() || !rep2.conflicts.is_empty() {
            return Err(format!("re-import of an export not clean: {rep2:?}"));
        }
        b.port.export(&two).map_err(|e| format!("export 2: {e}"))?;
        let (mut s1, mut s2) = (BTreeMap::new(), BTreeMap::new());
        snapshot(&one, "", &mut s1);
        snapshot(&two, "", &mut s2);
        if let Some((k, _)) = s1.iter().find(|(k, v)| s2.get(*k) != Some(v)) {
            return Err(format!("{k} changed on the second round"));
        }
        if s1.len() != s2.len() {
            return Err(format!("{} files then {}", s1.len(), s2.len()));
        }
        for (k, v) in s1.iter().filter(|(k, _)| k.ends_with(".json")) {
            let d: Value = serde_json::from_slice(v).map_err(|e| format!("{k}: {e}"))?;
            let blocks = d["body"].as_array().cloned().unwrap_or_default();
            let h = render(&blocks, &cfg);
            prop_gen::html::check(&h, &[EMBED_HOST]).map_err(|e| format!("{k}: {e}\n{h}"))?;
        }
        Ok(())
    });
    let (a, f) = (added.into_inner(), refused.into_inner());
    eprintln!("portable: {a} nodes added, {f} refused");
    assert!(
        a > 0 && f > 0,
        "generator too narrow: {a} added, {f} refused"
    );
}
