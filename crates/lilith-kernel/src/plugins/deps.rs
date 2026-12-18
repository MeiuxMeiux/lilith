//! Dependency resolution over manifests: every `requires` must be registered and the
//! graph must be acyclic. Returns ids in dependency order (dependencies first).

use std::collections::BTreeMap;

use super::Error;

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Visiting,
    Done,
}

/// `graph`: plugin id -> ids it requires. Deterministic (sorted) order.
pub(crate) fn resolve(graph: &BTreeMap<String, Vec<String>>) -> Result<Vec<String>, Error> {
    for (plugin, reqs) in graph {
        if let Some(r) = reqs.iter().find(|r| !graph.contains_key(*r)) {
            return Err(Error::MissingDependency {
                plugin: plugin.clone(),
                requires: r.clone(),
            });
        }
    }
    let mut marks = BTreeMap::new();
    let mut order = Vec::new();
    let mut path = Vec::new();
    for id in graph.keys() {
        visit(id, graph, &mut marks, &mut path, &mut order)?;
    }
    Ok(order)
}

fn visit(
    id: &str,
    graph: &BTreeMap<String, Vec<String>>,
    marks: &mut BTreeMap<String, Mark>,
    path: &mut Vec<String>,
    order: &mut Vec<String>,
) -> Result<(), Error> {
    match marks.get(id) {
        Some(Mark::Done) => return Ok(()),
        Some(Mark::Visiting) => {
            let start = path.iter().position(|p| p == id).unwrap_or(0);
            let mut cycle = path[start..].to_vec();
            cycle.push(id.to_string());
            return Err(Error::Cycle(cycle));
        }
        None => {}
    }
    marks.insert(id.to_string(), Mark::Visiting);
    path.push(id.to_string());
    for dep in graph.get(id).into_iter().flatten() {
        visit(dep, graph, marks, path, order)?;
    }
    path.pop();
    marks.insert(id.to_string(), Mark::Done);
    order.push(id.to_string());
    Ok(())
}
