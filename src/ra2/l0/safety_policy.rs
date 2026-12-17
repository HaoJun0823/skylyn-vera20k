//! Additional route and recovery review from legacy assist/safety.rs.
//! Reuse the previously migrated geometry, and never treat an empty or
//! incomplete route as positive native reachability.
use crate::core::{Fact, Tick};
use super::site_risk::{Cell, Envelope, cell_distance, crosses_mobile_range,
    path_enters_control_box, safe_leg};

pub const MAX_ROUTE_POINTS: usize = 4096;
pub const MAX_ENVELOPES: usize = 2048;
pub const MAX_FOOTPRINT_CELLS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Review { ClearOfKnownThreats, Threat, Unknown, WorkLimit }

/// A stationary post and every consecutive segment must be reviewed; a
/// straight endpoint check cannot certify an actual detour. Clear means
/// clear of projected threats, never guaranteed native safety.
pub fn review_capture_route(now: Tick, observed_at: Tick, from: Cell, to: Cell,
    route: &[Cell], reachable: &Fact<bool>, complete: &Fact<bool>,
    present_fire: &Fact<bool>, hard: &[Envelope], mobile: &[Envelope]) -> Review {
    if now != observed_at || reachable.known() != Some(&true)
        || complete.known() != Some(&true) || present_fire.known().is_none() {
        return Review::Unknown;
    }
    if route.len() > MAX_ROUTE_POINTS || hard.len().saturating_add(mobile.len()) > MAX_ENVELOPES {
        return Review::WorkLimit;
    }
    if hard.iter().chain(mobile).any(|g| g.reach < 0) { return Review::Unknown; }
    if route.last().copied().unwrap_or(from) != to { return Review::Unknown; }
    if present_fire.known() == Some(&true) { return Review::Threat; }
    let clear = |a, b| safe_leg(hard, a, b, false)
        && mobile.iter().all(|g| !crosses_mobile_range(a, b, g.at, g.reach));
    if !clear(from, from) { return Review::Threat; }
    let mut last = from;
    for &next in route {
        if !clear(last, next) { return Review::Threat; }
        last = next;
    }
    Review::ClearOfKnownThreats
}

/// A fixed hostile contact is retired by positive ownership or a complete
/// current survey, not by elapsed time, partial fog, or absence of an ID.
pub fn footprint_surveyed(at: Cell, size: Cell, needs_sensor: bool,
    mut visible: impl FnMut(Cell) -> Fact<bool>,
    mut sensor: impl FnMut(Cell) -> Fact<bool>) -> bool {
    let (w, h) = (size.0.max(1), size.1.max(1));
    if usize::from(w).saturating_mul(usize::from(h)) > MAX_FOOTPRINT_CELLS { return false; }
    for dy in 0..h {
        for dx in 0..w {
            let Some(p) = at.0.checked_add(dx).zip(at.1.checked_add(dy)) else { return false; };
            if visible(p).known() != Some(&true)
                || (needs_sensor && sensor(p).known() != Some(&true)) { return false; }
        }
    }
    true
}
pub fn retain_fixed_contact(owned: &Fact<bool>, seen: &Fact<bool>, surveyed: bool) -> bool {
    owned.known() != Some(&true) && (seen.known() != Some(&false) || !surveyed)
}

pub fn exposure(guns: &[Envelope], at: Cell) -> (usize, u64) {
    guns.iter().fold((0usize, 0u64), |(count, depth), gun| {
        let d = cell_distance(gun.at, at);
        if d <= gun.reach {
            (count.saturating_add(1), depth.saturating_add((i64::from(gun.reach) - i64::from(d) + 1) as u64))
        } else { (count, depth) }
    })
}
pub fn escape_reduces(guns: &[Envelope], from: Cell, to: Cell) -> bool {
    guns.len() <= MAX_ENVELOPES && guns.iter().all(|g| g.reach >= 0)
        && exposure(guns, to) < exposure(guns, from)
        && guns.iter().all(|gun| cell_distance(gun.at, from) <= gun.reach
            || !path_enters_control_box(from, to, gun.at, gun.reach))
}
/// A bounded collateral sidestep inside an already evaluated assault
/// envelope may not deepen exposure or enter a new envelope.
pub fn lateral_leg(guns: &[Envelope], from: Cell, to: Cell) -> bool {
    guns.len() <= MAX_ENVELOPES && guns.iter().all(|gun| {
        if gun.reach < 0 { return false; }
        let start = cell_distance(gun.at, from);
        if start > gun.reach { !path_enters_control_box(from, to, gun.at, gun.reach) }
        else { cell_distance(gun.at, to) >= start
            && (start == 0 || !path_enters_control_box(from, to, gun.at, start - 1)) }
    })
}
pub fn recovery_thresholds(hero: bool, elite: bool) -> (u16, u16) {
    if hero { (750, 850) } else if elite { (550, 700) } else { (300, 600) }
}
pub fn counter_finish_window(hp: i32, output90_milli: u64, horizon: Tick) -> bool {
    hp > 0 && horizon > 0
        && u128::from(output90_milli) * u128::from(horizon) >= (hp as u128) * 90_000
}
