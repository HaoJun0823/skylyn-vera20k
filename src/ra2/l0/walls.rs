//! Pure wall-ring and segment policy migrated from
//! `legacy/.../sim/strategy/assist/walls.rs`.
//!
//! The host resolves native wall ownership, terrain, occupants, placement
//! legality, and the building footprints. This module decides which observed
//! cells belong to the perimeter, which segment would close a safe run, and
//! whether a wall purchase fits the defensive queue and shared wallet.

use std::collections::{BTreeSet, HashSet};

pub type Cell = (u16, u16);

pub const WALL_CREDITS: i32 = 2_000;
pub const WALL_MIN_STRUCTURES: usize = 4;
pub const WALL_SEGMENT_CAP: usize = 72;
pub const WALL_OFFSET_CELLS: i32 = 1;
pub const BASE_WALL_RADIUS: i32 = 12;

const CARDINAL: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtectedStructure {
    pub entity: u64,
    pub cell: Cell,
    pub foundation: (u16, u16),
    pub is_building: bool,
    pub protect_with_wall: bool,
}

pub fn protected(is_building: bool, protect_with_wall: bool) -> bool {
    is_building && protect_with_wall
}

/// One-cell perimeter around the outside of a rectangular foundation.
pub fn perimeter(cell: Cell, foundation: (u16, u16)) -> Vec<Cell> {
    let (width, height) = (
        i32::from(foundation.0.max(1)),
        i32::from(foundation.1.max(1)),
    );
    let (x0, y0) = (i32::from(cell.0), i32::from(cell.1));
    let (x1, y1) = (x0 + width - 1, y0 + height - 1);
    let mut cells = Vec::new();
    for y in (y0 - 1)..=(y1 + 1) {
        for x in (x0 - 1)..=(x1 + 1) {
            if !(x < x0 || x > x1 || y < y0 || y > y1) || x < 0 || y < 0 {
                continue;
            }
            if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) {
                cells.push((x, y));
            }
        }
    }
    cells
}

/// Ring at an arbitrary offset. Offset one is the cell beside the foundation.
pub fn ring_at(cell: Cell, foundation: (u16, u16), offset: i32) -> Vec<Cell> {
    let back = u16::try_from(offset.max(1) - 1).unwrap_or(0);
    perimeter(
        (cell.0.saturating_sub(back), cell.1.saturating_sub(back)),
        (
            foundation.0.saturating_add(2 * back),
            foundation.1.saturating_add(2 * back),
        ),
    )
}

/// A one-cell opening on the perimeter, furthest from the enemy direction
/// and then closest to the middle of that side.
pub fn gate_cell(ring: &[Cell], centre: Cell, enemy_direction: (i32, i32)) -> Option<Cell> {
    if enemy_direction == (0, 0) {
        return None;
    }
    ring.iter().copied().min_by_key(|(x, y)| {
        let dx = i32::from(*x) - i32::from(centre.0);
        let dy = i32::from(*y) - i32::from(centre.1);
        (
            dx * enemy_direction.0 + dy * enemy_direction.1,
            (dx * enemy_direction.1 - dy * enemy_direction.0).abs(),
            (*x, *y),
        )
    })
}

pub fn cell_distance(a: Cell, b: Cell) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}

/// Build the single primary-base outline from rule-marked protected buildings.
/// Entity order anchors the radius before the centroid is calculated, so a
/// remote captured structure cannot pull the wall plan away from home.
pub fn planned_ring(
    structures: &[ProtectedStructure],
    occupied_foundations: &BTreeSet<Cell>,
) -> Option<(Cell, Vec<Cell>)> {
    let mut targets: Vec<_> = structures
        .iter()
        .copied()
        .filter(|s| protected(s.is_building, s.protect_with_wall))
        .collect();
    targets.sort_by_key(|s| s.entity);
    let anchor = targets.first()?.cell;
    targets.retain(|s| cell_distance(s.cell, anchor) <= BASE_WALL_RADIUS);

    let count = i64::try_from(targets.len()).ok()?.max(1);
    let (sum_x, sum_y) = targets.iter().fold((0_i64, 0_i64), |(x, y), s| {
        (x + i64::from(s.cell.0), y + i64::from(s.cell.1))
    });
    let centre = (u16::try_from(sum_x / count).ok()?, u16::try_from(sum_y / count).ok()?);

    let mut ring = BTreeSet::new();
    for target in targets {
        ring.extend(ring_at(target.cell, target.foundation, WALL_OFFSET_CELLS));
    }
    ring.retain(|cell| !occupied_foundations.contains(cell));
    Some((centre, ring.into_iter().collect()))
}

/// The perimeter is reserved only after at least one own segment is present;
/// before that, ordinary expansion retains its usual site choices.
pub fn active_ring_reservation(ring: &[Cell], own_walls: &BTreeSet<Cell>) -> BTreeSet<Cell> {
    if ring.iter().any(|cell| own_walls.contains(cell)) {
        ring.iter().copied().collect()
    } else {
        BTreeSet::new()
    }
}

/// Number of cells native wall autofill would close from a candidate endpoint.
/// A blocked or out-of-range gap is not treated as a buildable run.
pub fn autofill_gain(
    cell: Cell,
    limit: usize,
    walled: impl Fn(Cell) -> bool,
    free: impl Fn(Cell) -> bool,
) -> usize {
    if limit == 0 {
        return 0;
    }
    let mut best = 0;
    for (dx, dy) in CARDINAL {
        let (mut x, mut y) = (i32::from(cell.0), i32::from(cell.1));
        for step in 1..=limit {
            x += dx;
            y += dy;
            let (Ok(cx), Ok(cy)) = (u16::try_from(x), u16::try_from(y)) else {
                break;
            };
            let next = (cx, cy);
            if walled(next) {
                best = best.max(step - 1);
                break;
            }
            if !free(next) {
                break;
            }
        }
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallSiteFacts {
    pub cell: Cell,
    /// Native legality, terrain, current occupants and existing wall ownership
    /// have already been resolved by the host.
    pub free: bool,
    pub near_refinery_unloading_lane: bool,
    pub autofill_gain: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub cell: Cell,
    pub standing: usize,
    pub fill: usize,
}

/// Choose the closest admissible ring cell. The planner refuses any cell that
/// would trigger additional native autofill, preserving roads and unloading lanes.
pub fn next_segment(
    centre: Cell,
    ring: &[Cell],
    own_walls: &BTreeSet<Cell>,
    sites: &[WallSiteFacts],
) -> Option<Segment> {
    let ring_set: HashSet<_> = ring.iter().copied().collect();
    let standing = own_walls.iter().filter(|cell| ring_set.contains(cell)).count();
    if standing >= WALL_SEGMENT_CAP {
        return None;
    }
    let cell = sites
        .iter()
        .filter(|site| {
            ring_set.contains(&site.cell)
                && site.free
                && !site.near_refinery_unloading_lane
                && site.autofill_gain == 0
        })
        .map(|site| site.cell)
        .min_by_key(|cell| (squared_distance(*cell, centre), *cell))?;
    Some(Segment { cell, standing, fill: 0 })
}

fn squared_distance(a: Cell, b: Cell) -> u64 {
    let dx = u64::from(a.0.abs_diff(b.0));
    let dy = u64::from(a.1.abs_diff(b.1));
    dx * dx + dy * dy
}

/// Basic queue gate used before the later infiltration-specific wall policy.
pub fn wall_segment_queue_admitted(free_credits: i32, defense_line_busy: bool, has_segment: bool) -> bool {
    free_credits >= WALL_CREDITS && !defense_line_busy && has_segment
}

/// Select a free post outside the ring within the legacy three-cell scan.
/// Ties retain the same dy/dx scan order as the native adapter.
pub fn outward_cell(
    ring: &BTreeSet<Cell>,
    occupied: &BTreeSet<Cell>,
    wall_cells: &BTreeSet<Cell>,
    walkable: &BTreeSet<Cell>,
    map_size: (u16, u16),
    centre: Cell,
    from: Cell,
) -> Option<Cell> {
    let mut best: Option<(Cell, bool, u64)> = None;
    for dy in -3_i32..=3 {
        for dx in -3_i32..=3 {
            let (Ok(x), Ok(y)) = (
                u16::try_from(i32::from(from.0) + dx),
                u16::try_from(i32::from(from.1) + dy),
            ) else {
                continue;
            };
            if map_size.0 > 0 && (x >= map_size.0 || y >= map_size.1) {
                continue;
            }
            let cell = (x, y);
            if ring.contains(&cell)
                || occupied.contains(&cell)
                || wall_cells.contains(&cell)
                || !walkable.contains(&cell)
            {
                continue;
            }
            let outward = cell_distance(cell, centre) > cell_distance(from, centre);
            let distance = squared_distance(cell, from);
            let replace = best.is_none_or(|(_, held_outward, held_distance)| {
                outward > held_outward || (outward == held_outward && distance < held_distance)
            });
            if replace {
                best = Some((cell, outward, distance));
            }
        }
    }
    best.map(|(cell, _, _)| cell)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SafeWallQueueContext {
    pub refineries: usize,
    pub harvesters: usize,
    pub mobilizing: bool,
    pub tick: u64,
    pub wall_order_after: u64,
    pub emergency_spending: bool,
    pub power_blackout: bool,
    pub power_short: bool,
    pub free: i32,
    pub income: Option<i32>,
    pub under_attack: bool,
    pub defense_line_busy: bool,
    pub defense_proposed: bool,
    pub armed_ring: usize,
    pub infiltration_risk: bool,
    pub segment_in_production: bool,
    pub site_legal: bool,
    pub committed: i32,
    pub price: i32,
    pub yard_reserve: i32,
    pub quality_reserve: i32,
    pub pending_production_commands: bool,
    pub intent_on_cooldown: bool,
}

/// Migration of `build.rs::queue_safe_walls`. Wall construction is a low
/// priority investment and must preserve both the shared wallet and Defense line.
pub fn safe_wall_queue_admitted(c: SafeWallQueueContext) -> bool {
    if c.refineries == 0
        || c.harvesters == 0
        || c.mobilizing
        || c.tick < c.wall_order_after
        || c.emergency_spending
        || c.power_blackout
        || c.power_short
        || c.free < 3_500
        || c.income.is_some_and(|income| income <= 0)
        || c.under_attack
        || c.defense_line_busy
        || c.defense_proposed
        || c.armed_ring < 2
        || !c.infiltration_risk
        || c.segment_in_production
        || !c.site_legal
        || c.pending_production_commands
        || c.intent_on_cooldown
    {
        return false;
    }
    let available = c
        .free
        .saturating_sub(2_500)
        .saturating_sub(c.yard_reserve)
        .saturating_sub(c.quality_reserve);
    super::strategic_buildings::two_strip_budget_admits(available, c.committed, c.price)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perimeter_and_offset_match_one_cell_building_ring() {
        let ring = perimeter((10, 10), (2, 2));
        assert_eq!(ring.len(), 12);
        assert_eq!(ring_at((10, 10), (2, 2), WALL_OFFSET_CELLS), ring);
        assert!(ring.contains(&(9, 9)) && ring.contains(&(12, 12)));
        assert!(!ring.contains(&(10, 10)));
    }

    #[test]
    fn gate_is_farthest_from_threat_and_no_direction_keeps_ring_closed() {
        let ring = perimeter((10, 10), (2, 2));
        assert_eq!(gate_cell(&ring, (11, 11), (1, 0)), Some((9, 11)));
        assert_eq!(gate_cell(&ring, (11, 11), (0, 1)), Some((11, 9)));
        assert_eq!(gate_cell(&ring, (11, 11), (0, 0)), None);
    }

    #[test]
    fn primary_wall_plan_uses_protected_buildings_and_ignores_remote_sites() {
        let targets = [
            ProtectedStructure { entity: 9, cell: (100, 100), foundation: (2, 2), is_building: true, protect_with_wall: true },
            ProtectedStructure { entity: 2, cell: (20, 20), foundation: (2, 2), is_building: true, protect_with_wall: true },
            ProtectedStructure { entity: 3, cell: (22, 20), foundation: (2, 2), is_building: true, protect_with_wall: true },
            ProtectedStructure { entity: 4, cell: (21, 20), foundation: (2, 2), is_building: false, protect_with_wall: true },
        ];
        let (centre, ring) = planned_ring(&targets, &BTreeSet::new()).unwrap();
        assert_eq!(centre, (21, 20));
        assert!(ring.contains(&(19, 20)) && ring.contains(&(24, 20)));
        assert!(!ring.contains(&(99, 100)));
    }

    #[test]
    fn wall_reserves_ring_only_after_a_segment_stands() {
        let ring = perimeter((10, 10), (1, 1));
        assert!(active_ring_reservation(&ring, &BTreeSet::new()).is_empty());
        let expected: BTreeSet<_> = ring.iter().copied().collect();
        assert_eq!(active_ring_reservation(&ring, &BTreeSet::from([(9, 9)])), expected);
    }

    #[test]
    fn native_autofill_counts_only_clear_gaps_inside_guard_range() {
        let walled = |cell: Cell| cell == (10, 10);
        let free = |(x, y): Cell| y == 10 && (11..=14).contains(&x);
        assert_eq!(autofill_gain((14, 10), 8, walled, free), 3);
        assert_eq!(autofill_gain((11, 10), 8, walled, free), 0);
        assert_eq!(autofill_gain((14, 10), 3, walled, free), 0);
        assert_eq!(autofill_gain((14, 10), 8, walled, |c| free(c) && c.0 != 13), 0);
    }

    #[test]
    fn segment_choice_skips_refinery_lanes_and_any_native_autofill() {
        let ring = vec![(9, 9), (10, 9), (11, 9)];
        let sites = [
            WallSiteFacts { cell: (9, 9), free: true, near_refinery_unloading_lane: true, autofill_gain: 0 },
            WallSiteFacts { cell: (10, 9), free: true, near_refinery_unloading_lane: false, autofill_gain: 2 },
            WallSiteFacts { cell: (11, 9), free: true, near_refinery_unloading_lane: false, autofill_gain: 0 },
        ];
        let segment = next_segment((10, 10), &ring, &BTreeSet::new(), &sites).unwrap();
        assert_eq!(segment.cell, (11, 9));
        assert_eq!(segment.fill, 0);
    }

    #[test]
    fn wall_queue_waits_for_defenses_income_and_a_safe_budget() {
        assert!(wall_segment_queue_admitted(2_000, false, true));
        assert!(!wall_segment_queue_admitted(1_999, false, true));
        assert!(!wall_segment_queue_admitted(2_000, true, true));
        assert!(!wall_segment_queue_admitted(2_000, false, false));
        let ready = SafeWallQueueContext {
            refineries: 2, harvesters: 2, tick: 100, wall_order_after: 50,
            free: 7_000, income: Some(900), armed_ring: 2, infiltration_risk: true,
            site_legal: true, price: 500, ..Default::default()
        };
        assert!(safe_wall_queue_admitted(ready));
        assert!(!safe_wall_queue_admitted(SafeWallQueueContext { under_attack: true, ..ready }));
        assert!(!safe_wall_queue_admitted(SafeWallQueueContext { defense_line_busy: true, ..ready }));
        assert!(!safe_wall_queue_admitted(SafeWallQueueContext { armed_ring: 1, ..ready }));
        assert!(!safe_wall_queue_admitted(SafeWallQueueContext { free: 3_499, ..ready }));
    }
}
