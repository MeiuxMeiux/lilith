//! W3-04b route scanner: every `.route(path, method_router)` in lilithd's source (plus the
//! kernel shell), as `(METHOD, path)`. axum cannot list a router's routes, so this reads
//! the code that builds it; `route_perms.rs` then probes each pair on the live app.
//! - path: a literal, `&format!("{d}/x/{{id}}")` over same-file `let`/`const` strs, or a
//!   same-file `const`; `path` in a fold over `ui::PAGES` expands to every page.
//! - methods: `get( post( put( delete( patch( any(` at the top level of the 2nd arg only.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const METHODS: [&str; 6] = ["get", "post", "put", "delete", "patch", "any"];

/// Args of the call whose `(` is at `open` (route paths hold only balanced braces).
fn args(s: &str, open: usize) -> Vec<String> {
    let (mut depth, mut out, mut cur) = (0i32, Vec::new(), String::new());
    for ch in s[open + 1..].chars() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => break,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(std::mem::take(&mut cur).trim().to_string());
                continue;
            }
            _ => {}
        }
        cur.push(ch);
    }
    out.push(cur.trim().to_string());
    out.retain(|a| !a.is_empty()); // a trailing comma
    out
}

/// The text between the first pair of double quotes.
fn literal(s: &str) -> Option<String> {
    let a = s.find('"')? + 1;
    Some(s[a..a + s[a..].find('"')?].to_string())
}

/// `let NAME = "..";` and `const NAME: &str = "..";` in one file.
fn strs(src: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for l in src.lines().map(str::trim) {
        let rest = l
            .strip_prefix("let ")
            .or_else(|| l.split_once("const ").map(|x| x.1));
        let Some((name, val)) = rest.and_then(|r| r.split_once('=')) else {
            continue;
        };
        let name = name.split(':').next().unwrap_or("").trim();
        if let (Some(v), true) = (literal(val), val.trim().starts_with('"')) {
            out.insert(name.to_string(), v);
        }
    }
    out
}

fn resolve(arg: &str, vars: &BTreeMap<String, String>) -> Vec<String> {
    let a = arg.trim_start_matches('&');
    if a.starts_with('"') {
        return literal(a).into_iter().collect();
    }
    if let Some(f) = a.strip_prefix("format!(") {
        let mut p = literal(f).unwrap_or_default();
        p = p.replace("{{", "\u{1}").replace("}}", "\u{2}");
        for (k, v) in vars {
            p = p.replace(&format!("{{{k}}}"), v);
        }
        return vec![p.replace('\u{1}', "{").replace('\u{2}', "}")];
    }
    if a == "path" {
        return lilithd::ui::PAGES.iter().map(|p| p.to_string()).collect();
    }
    vec![vars.get(a).cloned().expect("route path not resolvable")]
}

/// Top-level method calls in a method-router expression, upper-cased.
fn methods(expr: &str) -> Vec<String> {
    let (mut depth, mut out) = (0i32, Vec::new());
    for (i, ch) in expr.char_indices() {
        match ch {
            '(' => {
                if depth == 0 {
                    let start = expr[..i]
                        .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .map_or(0, |j| j + 1);
                    let name = &expr[start..i];
                    let lead = start == 0 || expr[..start].ends_with(['.', ':']);
                    if lead && METHODS.contains(&name) {
                        out.push(name.to_uppercase());
                    }
                }
                depth += 1;
            }
            ')' => depth -= 1,
            _ => {}
        }
    }
    out
}

/// Every `(METHOD, path)` routed in `src` (line comments dropped first).
pub fn scan_src(src: &str) -> BTreeSet<(String, String)> {
    let code: String = src
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .map(|l| format!("{l}\n"))
        .collect();
    let vars = strs(&code);
    let mut out = BTreeSet::new();
    for (i, _) in code.match_indices(".route(") {
        let a = args(&code, i + ".route".len());
        assert_eq!(a.len(), 2, "route call needs 2 args: {a:?}");
        for p in resolve(&a[0], &vars) {
            for m in methods(&a[1]) {
                out.insert((m, p.clone()));
            }
        }
    }
    out
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// lilithd's `src/**`, the kernel shell (`/healthz`, `/version`, `/assets`) and the
/// vault routes nested under `/admin/api` (from the vault's own `ROUTES` list).
pub fn scan() -> BTreeSet<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rs_files(&root.join("src"), &mut files);
    let kernel = root.join("../../crates/lilith-kernel/src/http");
    files.extend([kernel.join("mod.rs"), kernel.join("assets.rs")]);
    let mut out: BTreeSet<_> = lilith_vault::api::ROUTES
        .iter()
        .map(|(m, p)| (m.to_string(), format!("/admin/api{p}")))
        .collect();
    for f in files {
        out.extend(scan_src(&std::fs::read_to_string(&f).unwrap()));
    }
    out
}
