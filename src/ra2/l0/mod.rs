pub mod combat;
pub mod legacy_timing;

use crate::core::{ActorId, Domain, Fact};
use crate::ra2::world::{Goal, Mode, World};
use std::collections::BTreeSet;

/// Minimal interpreter of the host's observed mobility facts. An unknown
/// compiled speed or missing category is not a fabricated movement method.
pub fn native_mobility(category_mobile: Option<bool>, speed: Option<i64>) -> Fact<BTreeSet<Mode>> {
    match (category_mobile, speed) {
        (Some(false), _) | (Some(true), Some(0)) => Fact::Known(BTreeSet::new()),
        (Some(true), Some(n)) if n > 0 => Fact::Known(BTreeSet::from([Mode::Native])),
        _ => Fact::Unknown,
    }
}
pub fn distance(a: (i32, i32), b: (i32, i32)) -> u64 {
    u64::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub actor: ActorId,
    pub estimated_distance: u64,
}
/// L0 provides candidates and estimates, not resource reservations or routes.
/// It never aggregates group members' capabilities.
pub fn movement_candidates(world: &World, goal: &Goal, candidates: &[ActorId]) -> Vec<Candidate> {
    let Goal::Reach { cell: _, xy } = goal;
    let mut result: Vec<_> = candidates
        .iter()
        .filter_map(|id| {
            let unit = world.actors.get(id)?;
            if !world.authority.permits(*id, Domain::Forces) || unit.position.known().is_none() {
                return None;
            }
            let modes = unit.movement.known()?;
            if modes.is_empty() {
                return None;
            }
            Some(Candidate {
                actor: *id,
                estimated_distance: unit.xy.map(|p| distance(p, *xy)).unwrap_or(u64::MAX),
            })
        })
        .collect();
    result.sort_by_key(|c| (c.estimated_distance, c.actor));
    result.dedup_by_key(|c| c.actor);
    result
}
