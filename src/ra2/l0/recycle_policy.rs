//! Controlled-prize recycling policy migrated from Legacy `assist/recycle.rs`.
//! Native ownership, cursor legality, route checks, and command submission are
//! host facts. This module only admits and ranks already verified options.

use std::cmp::Reverse;

pub type Cell = (u16, u16);

pub const MIN_REFUND: i32 = 80;
pub const MAX_ROUTE_CELLS: i32 = 44;
pub const GRIND_RETRY_FRAMES: u64 = 150;
pub const CONTROL_RETRY_FRAMES: u64 = 240;

pub const fn worker_ready(under_attack: bool, now: u64, retry_after: u64) -> bool {
    !under_attack && now >= retry_after
}

/// A controlled prize is an economic option, not automatically disposable.
/// Healthy fighters and strategically valuable support platforms are kept.
pub const fn worth_recycling(
    controlled: bool,
    refund: i32,
    fighter: bool,
    health_permille: u16,
    valuable_role: bool,
) -> bool {
    controlled && refund >= MIN_REFUND && !valuable_role
        && (!fighter || health_permille <= 300)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecycleCategory {
    Infantry,
    Vehicle,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecycleUnitFacts {
    pub actor: u64,
    pub cell: Cell,
    pub controllable: bool,
    pub in_service: bool,
    pub ordered_this_frame: bool,
    pub tracked_task: bool,
    pub tracked_hold: bool,
    pub inside_transport: bool,
    pub controlled_by_own_controller: bool,
    pub category: RecycleCategory,
    pub yard_maker: bool,
    pub harvester: bool,
    pub engineer: bool,
    pub spy: bool,
    pub resource_gatherer: bool,
    pub spawned: bool,
    pub refund: i32,
    pub fighter: bool,
    pub health_permille: u16,
    /// Seats or mind-control capability make the prize operationally useful.
    pub valuable_role: bool,
}

impl RecycleUnitFacts {
    pub const fn eligible(self) -> bool {
        self.controllable && !self.in_service && !self.ordered_this_frame
            && !self.tracked_task && !self.tracked_hold && !self.inside_transport
            && matches!(self.category, RecycleCategory::Infantry | RecycleCategory::Vehicle)
            && !self.yard_maker && !self.harvester && !self.engineer && !self.spy
            && !self.resource_gatherer && !self.spawned
            && worth_recycling(self.controlled_by_own_controller, self.refund,
                self.fighter, self.health_permille, self.valuable_role)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrinderFacts {
    pub entity: u64,
    pub cell: Cell,
    pub orderable: bool,
    pub grinding: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecyclePairFacts {
    pub unit: RecycleUnitFacts,
    pub grinder: GrinderFacts,
    pub distance_squared: u64,
    pub reachable: bool,
    pub native_grind_cursor: bool,
    pub safe_post: bool,
    pub enemy_near_unit: bool,
    pub enemy_near_grinder: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecycleChoice {
    pub actor: u64,
    pub grinder: u64,
    pub from: Cell,
    pub destination: Cell,
    pub refund: i32,
}

/// Choose one confirmed opportunity: shortest route, then larger refund,
/// then stable actor and grinder identity.
pub fn choose_recycle(pairs: &[RecyclePairFacts]) -> Option<RecycleChoice> {
    pairs.iter().copied()
        .filter(|pair| pair.unit.eligible() && pair.grinder.orderable
            && pair.grinder.grinding
            && pair.distance_squared <= (MAX_ROUTE_CELLS * MAX_ROUTE_CELLS) as u64
            && pair.reachable && pair.native_grind_cursor && pair.safe_post
            && !pair.enemy_near_unit && !pair.enemy_near_grinder)
        .min_by_key(|pair| (pair.distance_squared, Reverse(pair.unit.refund),
            pair.unit.actor, pair.grinder.entity))
        .map(|pair| RecycleChoice {
            actor: pair.unit.actor,
            grinder: pair.grinder.entity,
            from: pair.unit.cell,
            destination: pair.grinder.cell,
            refund: pair.unit.refund,
        })
}

/// One currently visible neutral-control opportunity. `controller_order`
/// preserves census precedence before distance and target identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeutralControlPair {
    pub controller_order: usize,
    pub controller: u64,
    pub target: u64,
    pub target_cell: Cell,
    pub distance_squared: u64,
    pub controllable: bool,
    pub in_service: bool,
    pub ordered_this_frame: bool,
    pub tracked_hold: bool,
    pub current_attack: bool,
    pub tracked_task: bool,
    pub mind_control_reach_cells: Option<i32>,
    pub visible_neutral_vehicle: bool,
    pub safe_post: bool,
    pub enemy_near_target: bool,
    pub native_can_control: bool,
}

impl NeutralControlPair {
    fn eligible(self) -> bool {
        let Some(reach) = self.mind_control_reach_cells else { return false; };
        let bounded = u64::try_from(reach.max(0)).unwrap_or(0).saturating_pow(2).min(100);
        self.controllable && !self.in_service && !self.ordered_this_frame
            && !self.tracked_hold && !self.current_attack && !self.tracked_task
            && self.visible_neutral_vehicle && self.distance_squared <= bounded
            && self.safe_post && !self.enemy_near_target && self.native_can_control
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeutralControlChoice {
    pub controller: u64,
    pub target: u64,
    pub target_cell: Cell,
}

pub fn choose_neutral_control(pairs: &[NeutralControlPair]) -> Option<NeutralControlChoice> {
    pairs.iter().copied().filter(|pair| pair.eligible())
        .min_by_key(|pair| (pair.controller_order, pair.distance_squared, pair.target))
        .map(|pair| NeutralControlChoice {
            controller: pair.controller,
            target: pair.target,
            target_cell: pair.target_cell,
        })
}
