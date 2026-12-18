//! Bounded tactical advice; no command authority or second task ledger.
use super::{Contact, Point, Unit, dist};

#[derive(Clone, Copy, Debug, Default)]
pub struct TargetIntel {
    pub health_permille: Option<u16>,
    pub economic: bool,
}

/// A soft allocation cap, not a prediction of lethal damage.
pub fn assignment_limit(intel: Option<&TargetIntel>) -> usize {
    match intel.and_then(|i| i.health_permille) {
        Some(1..=250) => 1,
        Some(251..=600) => 2,
        _ => 3,
    }
}

/// Local mobile threats and nearby economic assets receive a bounded discount.
/// Distance still matters; unknown health does not become a weak target.
pub fn target_rank(c: &Contact, intel: Option<&TargetIntel>, distance: i32, assigned: usize) -> (i64, i64) {
    let discount = if !c.building { 4 } else if intel.is_some_and(|i| i.economic) { 3 } else { 0 };
    let weak = if intel.and_then(|i| i.health_permille).is_some_and(|hp| hp > 0 && hp <= 250) { 2 } else { 0 };
    (i64::from(distance) * 2 - discount - weak + assigned.min(32) as i64 * 3, c.target)
}

/// Local numerical support proxy, not firepower or route reachability.
/// Partial visibility cannot establish a favorable offensive engagement.
pub fn supported(anchor: Point, goal: Point, free: &[&Unit], contacts: &[Contact], complete: bool) -> bool {
    if !complete { return false; }
    let friends = free.iter().filter(|u| dist(u.xy, anchor) <= 12 && u.hp > 600).count();
    let threats = contacts.iter().filter(|c| !c.building && dist(c.xy, goal) <= 12).count();
    friends >= 6 && friends >= threats.saturating_add(1)
}
