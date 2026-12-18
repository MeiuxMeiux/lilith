//! Tests for the manifest field grammar (kept beside it; the parent holds the rules).

use super::{valid_id, valid_name, valid_secret};

#[test]
fn grammar_edges() {
    assert!(valid_id(&"a".repeat(48)) && !valid_id(&"a".repeat(49)));
    for bad in ["ledger", "audit", "audit-log", "vault-x", "user", "sqlite"] {
        assert!(!valid_id(bad), "{bad:?} is reserved");
    }
    assert!(valid_id("ledgers") && valid_id("nocturne-audit") && valid_id("mail"));
    assert!(valid_name("settings.schema.json") && valid_name("openrouter_api_key"));
    for bad in [
        "", "..", "a..b", "/etc/x", "a/b", "a\\b", "a\0", "Key", ".x", "_x",
    ] {
        assert!(!valid_name(bad), "{bad:?}");
    }
    assert!(valid_secret("sms/twilio_basic") && valid_secret("a/b/c") && valid_secret("key"));
    for bad in [
        "a/b/c/d", "/x", "x/", "a//b", "sms/../x", "../x", "Sms/x", "a\\b",
    ] {
        assert!(!valid_secret(bad), "{bad:?}");
    }
}

/// Core `CREATE TABLE` names in non-test code of `dir` (plugin crates and tests skipped).
fn core_tables(dir: &std::path::Path, out: &mut Vec<String>) {
    let skip = ["target", "tests", "fixtures", "node_modules"];
    if dir.join("plugin.toml").exists() {
        return;
    }
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let (p, name) = (e.path(), e.file_name().to_string_lossy().to_string());
        if p.is_dir() && !skip.contains(&name.as_str()) {
            core_tables(&p, out);
        } else if !name.contains("test") && (name.ends_with(".rs") || name.ends_with(".sql")) {
            let text = std::fs::read_to_string(&p).unwrap().to_ascii_lowercase();
            let code = text.split("#[cfg(test)]").next().unwrap_or("");
            for part in code.split("create table").skip(1) {
                let t = part
                    .trim_start()
                    .trim_start_matches("if not exists")
                    .trim_start();
                let t = t.trim_start_matches('"');
                let end = t.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
                out.push(t[..end.unwrap_or(t.len())].to_string());
            }
        }
    }
}

/// BETA-PL-03 guard: no core table falls under any id `valid_id` allows.
#[test]
fn no_core_table_is_under_an_allowed_plugin_prefix() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut tables = Vec::new();
    core_tables(&root.join("crates"), &mut tables);
    core_tables(&root.join("apps"), &mut tables);
    assert!(tables.len() >= 30, "scan found only {tables:?}");
    for t in &tables {
        for (k, _) in t.match_indices('_').filter(|(k, _)| *k > 0) {
            let id = t[..k].replace('_', "-");
            assert!(
                !valid_id(&id),
                "core table {t} falls under plugin id {id:?}"
            );
        }
    }
}
