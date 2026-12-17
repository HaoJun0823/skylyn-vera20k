//! Shared per-entity mode-filtered route query (original Alpha 01 graph algorithm).
use crate::ra2::world::*;
use std::{cmp::Reverse,collections::{BTreeMap,BTreeSet,BinaryHeap}};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub cost: u64,
    pub steps: Vec<Edge>,
}
/// Local planner: search only the capabilities of THIS entity. Edges of
/// another entity are not admitted by group membership. For a real
/// mode-switching mechanic use an expanded (cell, mode, state) graph with
/// explicit transitions; this fixture graph assumes simultaneous availability.
pub fn route(
    graph: &LocalGraph,
    start: CellKey,
    target: CellKey,
    modes: &BTreeSet<Mode>,
) -> Option<Route> {
    if start == target {
        return Some(Route {
            cost: 0,
            steps: vec![],
        });
    }
    let mut dist = BTreeMap::from([(start, 0u64)]);
    let mut prev: BTreeMap<CellKey, Edge> = BTreeMap::new();
    let mut queue = BinaryHeap::from([Reverse((0u64, start))]);
    while let Some(Reverse((cost, at))) = queue.pop() {
        if dist.get(&at) != Some(&cost) {
            continue;
        }
        if at == target {
            let mut steps = Vec::new();
            let mut c = target;
            while c != start {
                let e = *prev.get(&c)?;
                steps.push(e);
                c = e.from;
            }
            steps.reverse();
            return Some(Route { cost, steps });
        }
        // Stable tie order. Expensive indexing can come after semantic parity.
        let mut edges: Vec<_> = graph
            .edges
            .iter()
            .copied()
            .filter(|e| e.from == at && e.cost > 0 && modes.contains(&e.mode))
            .collect();
        edges.sort();
        for e in edges {
            let Some(next) = cost.checked_add(e.cost) else {
                continue;
            };
            if dist.get(&e.to).is_none_or(|old| next < *old) {
                dist.insert(e.to, next);
                prev.insert(e.to, e);
                queue.push(Reverse((next, e.to)));
            }
        }
    }
    None
}
