//! DS-08: the loader imports each island only when its element nears the viewport, so a page
//! never loads the whole island set up front. Every island's own graph (entry + static
//! imports, lazy `import()` chunks excluded) stays under a coarse raw backstop; the 8 kB gzip
//! budget per graph is enforced by ui/site-islands' test.

use std::collections::{HashMap, HashSet};

use lilithd::site::islands;

/// Served but fetched only on first open (dynamic import), so outside every initial graph.
const LAZY: [&str; 3] = [
    "site-islands/report-form.js",
    "site-islands/report-words.js",
    "site-islands/report-shots.js",
];

/// Static `import ... '<rel>'` targets of a module, as tree paths.
fn imports(path: &str, src: &str) -> Vec<String> {
    let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
    let mut out = Vec::new();
    for line in src.lines().filter(|l| l.starts_with("import ")) {
        let Some(rel) = line.rsplit('\'').nth(1) else {
            continue;
        };
        let mut norm: Vec<&str> = dir.split('/').collect();
        for c in rel.split('/') {
            match c {
                ".." => drop(norm.pop()),
                "." => {}
                c => norm.push(c),
            }
        }
        out.push(norm.join("/"));
    }
    out
}

#[test]
fn each_island_graph_is_small_and_served() {
    let srcs: HashMap<&str, &str> = islands::MODULES.iter().copied().collect();
    assert!(
        islands::NAMES.len() >= 9,
        "textfx, report and the motion islands"
    );
    for name in islands::NAMES {
        let mut todo = vec![format!("site-islands/{name}.js")];
        let mut seen = HashSet::new();
        while let Some(p) = todo.pop() {
            if LAZY.contains(&p.as_str()) || !seen.insert(p.clone()) {
                continue;
            }
            let src = srcs
                .get(p.as_str())
                .unwrap_or_else(|| panic!("{name}: {p} not served"));
            todo.extend(imports(&p, src));
        }
        let raw: usize = seen.iter().map(|p| srcs[p.as_str()].len()).sum();
        assert!(raw < 24 * 1024, "{name} island graph {raw} bytes raw");
    }
}
