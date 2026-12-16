use super::{l0, world::*};
use crate::core::{ActorId, ActorOutput, Coordinator, Domain, Evidence, Need, Task, TaskId};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap},
};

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
/// L3 is a persistent entity-associated policy, not a task implementation.
#[derive(Clone, Debug, Default)]
pub struct Actor {
    pub task: Option<TaskId>,
    pub last_step: Option<Action>,
    pub need: Option<Need>,
}
impl Actor {
    pub fn step(&mut self, task: &Task<Goal>, world: &World) -> ActorOutput<Action> {
        if self.task != Some(task.id) {
            self.task = Some(task.id);
            self.last_step = None;
            self.need = None;
        }
        let Goal::Reach { cell, xy: _ } = &task.spec.goal;
        let result = (|| {
            let unit = world.actors.get(&task.spec.actor)?;
            let at = *unit.position.known()?;
            if at == *cell {
                return Some(ActorOutput::Wait);
            }
            let modes = unit.movement.known()?;
            if let Some(graph) = &world.graph {
                match route(graph, at, *cell, modes).and_then(|r| r.steps.first().copied()) {
                    Some(e) => Some(ActorOutput::Step(Action::Move {
                        to: e.to,
                        mode: e.mode,
                    })),
                    None => Some(ActorOutput::Need(Need::RouteSupport)),
                }
            } else if modes.contains(&Mode::Native) {
                Some(ActorOutput::Step(Action::Move {
                    to: *cell,
                    mode: Mode::Native,
                }))
            } else {
                Some(ActorOutput::Need(Need::RouteSupport))
            }
        })()
        .unwrap_or(ActorOutput::Need(Need::Observation));
        match &result {
            ActorOutput::Step(a) => {
                self.last_step = Some(a.clone());
                self.need = None;
            }
            ActorOutput::Need(n) => {
                self.need = Some(n.clone());
            }
            ActorOutput::Wait => {
                self.need = None;
            }
        }
        result
    }
}
/// Task effect/progress interpretation; only observation can satisfy Reach.
/// A successful SDK return is deliberately not an input to this function.
pub fn observe_goal(task: &Task<Goal>, world: &World) -> Evidence {
    let Some(unit) = world.actors.get(&task.spec.actor) else {
        return Evidence::Unknown;
    };
    let Some(&at) = unit.position.known() else {
        return Evidence::Unknown;
    };
    let Goal::Reach { cell, xy } = &task.spec.goal;
    if at == *cell {
        return Evidence::Satisfied;
    }
    if let Some(graph) = &world.graph {
        return unit
            .movement
            .known()
            .and_then(|m| route(graph, at, *cell, m))
            .map(|r| Evidence::Remaining(r.cost))
            .unwrap_or(Evidence::Unknown);
    }
    unit.xy
        .map(|p| Evidence::Remaining(l0::distance(p, *xy).max(1)))
        .unwrap_or(Evidence::Unknown)
}
/// Entity-local memory is distinct from L2's task ledger.
#[derive(Default)]
pub struct ActorBank {
    entities: BTreeMap<ActorId, Actor>,
}
impl ActorBank {
    pub fn get(&self, id: ActorId) -> Option<&Actor> {
        self.entities.get(&id)
    }
    pub fn step(&mut self, task: &Task<Goal>, world: &World) -> ActorOutput<Action> {
        self.entities
            .entry(task.spec.actor)
            .or_default()
            .step(task, world)
    }
    pub fn reconcile(&mut self, world: &World) {
        // A missing position is not a death certificate. Keep entity-local
        // state while its grant remains valid; adapter owns actual identity.
        self.entities
            .retain(|id, _| world.authority.permits(*id, Domain::Forces));
    }

    pub fn release_inactive(&mut self, l2: &Coordinator<Goal>) {
        for actor in self.entities.values_mut() {
            if actor
                .task
                .is_some_and(|id| l2.task(id).is_none_or(|t| t.state.terminal()))
            {
                actor.task = None;
                actor.need = None;
                actor.last_step = None;
            }
        }
    }
}
