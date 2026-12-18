//! `lilith cards check`: the dependency graph has no cycle, and no two cards in one wave own
//! overlapping paths (prefix match, so a hive never puts two agents on one file).

use super::parse::{dep_ids, Card};
use std::collections::HashMap;

/// One problem: `kind` is "cycle" or "overlap"; `cards` the ids involved, in order.
#[derive(Debug)]
pub struct Finding {
    pub kind: &'static str,
    pub cards: Vec<String>,
    pub detail: String,
}

pub fn findings(all: &[Card]) -> Vec<Finding> {
    let mut out = cycles(all);
    out.extend(overlaps(all));
    out
}

/// Every dependency cycle found by a depth-first walk, reported once as `a -> b -> a`.
fn cycles(all: &[Card]) -> Vec<Finding> {
    let idx: HashMap<&str, usize> = all
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect();
    let edges: Vec<Vec<usize>> = all
        .iter()
        .map(|c| {
            c.deps
                .iter()
                .flat_map(|d| dep_ids(d, all))
                .filter_map(|d| idx.get(d.as_str()).copied())
                .collect()
        })
        .collect();
    // 0 = unseen, 1 = on the current path, 2 = finished.
    let mut state = vec![0u8; all.len()];
    let mut out = Vec::new();
    for start in 0..all.len() {
        let mut path = Vec::new();
        walk(start, &edges, &mut state, &mut path, &mut |cyc| {
            let mut ids: Vec<String> = cyc.iter().map(|&i| all[i].id.clone()).collect();
            ids.push(ids[0].clone());
            out.push(Finding {
                kind: "cycle",
                detail: format!("dependency cycle {}", ids.join(" -> ")),
                cards: ids,
            });
        });
    }
    out
}

fn walk(
    n: usize,
    edges: &[Vec<usize>],
    state: &mut [u8],
    path: &mut Vec<usize>,
    found: &mut dyn FnMut(&[usize]),
) {
    if state[n] == 2 {
        return;
    }
    if state[n] == 1 {
        if let Some(pos) = path.iter().position(|&p| p == n) {
            found(&path[pos..]);
        }
        return;
    }
    state[n] = 1;
    path.push(n);
    for &m in &edges[n] {
        walk(m, edges, state, path, found);
    }
    path.pop();
    state[n] = 2;
}

/// Pairs of cards in one wave whose owned paths overlap. A pair where one card depends on
/// the other (transitively) runs in order, never in parallel, so it is not a collision.
fn overlaps(all: &[Card]) -> Vec<Finding> {
    let mut out = Vec::new();
    for (i, a) in all.iter().enumerate() {
        let parallel = |b: &&Card| !reaches(all, &a.id, &b.id) && !reaches(all, &b.id, &a.id);
        for b in all[i + 1..]
            .iter()
            .filter(|b| b.wave == a.wave)
            .filter(parallel)
        {
            let hit = a
                .paths
                .iter()
                .find_map(|p| b.paths.iter().find(|q| overlap(p, q)).map(|q| (p, q)));
            if let Some((p, q)) = hit {
                out.push(Finding {
                    kind: "overlap",
                    cards: vec![a.id.clone(), b.id.clone()],
                    detail: format!("{} {p} overlaps {} {q} in {}", a.id, b.id, a.wave),
                });
            }
        }
    }
    out
}

/// Does `from` depend on `to`, directly or through other cards?
fn reaches(all: &[Card], from: &str, to: &str) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![from.to_string()];
    while let Some(id) = stack.pop() {
        let Some(c) = all.iter().find(|c| c.id == id) else {
            continue;
        };
        for d in c.deps.iter().flat_map(|d| dep_ids(d, all)) {
            if d == to {
                return true;
            }
            if seen.insert(d.clone()) {
                stack.push(d);
            }
        }
    }
    false
}

/// Prefix match on path components: `crates/x/` covers `crates/x/src/a.rs`, `crates/x`
/// covers `crates/x/...` but not `crates/xy`. A `*` matches within one component, judged by
/// the text before it (`tree*` meets `tree.js`; `crates/*/fonts*` meets `crates/a/`).
pub fn overlap(a: &str, b: &str) -> bool {
    let sa: Vec<&str> = a.trim_end_matches('/').split('/').collect();
    let sb: Vec<&str> = b.trim_end_matches('/').split('/').collect();
    sa.iter().zip(&sb).all(|(x, y)| segment(x, y))
}

fn segment(x: &str, y: &str) -> bool {
    match (x.split_once('*'), y.split_once('*')) {
        (None, None) => x == y,
        (Some((px, _)), None) => y.starts_with(px),
        (None, Some((py, _))) => x.starts_with(py),
        (Some((px, _)), Some((py, _))) => px.starts_with(py) || py.starts_with(px),
    }
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
