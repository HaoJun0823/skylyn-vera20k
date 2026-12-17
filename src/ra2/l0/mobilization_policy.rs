//! Opening procurement and release policy migrated from Legacy
//! `assist/mobilization.rs`. Effective rule fields and native candidate facts
//! are projected by the host.

use super::plan_policy::BuildPlanItem;

pub const ENFORCE_OPENING_WAVE: bool = false;
pub const OPENING_LIMIT: u64 = 9_000;
pub const SAMPLE_PERIOD: u64 = 45;
pub const WAVE_VEHICLES: usize = 3;
pub const WAVE_POINTS: i32 = 650;

#[derive(Clone, Copy, Debug)]
pub struct LineVehicleFacts {
    pub is_vehicle: bool,
    pub naval: bool,
    pub balloon_hover: bool,
    pub jumpjet: bool,
    pub flies: bool,
    pub gunner: bool,
    pub strength: i32,
    pub speed: i32,
    pub resource_gatherer: bool,
    pub spawned: bool,
    pub combat_unit: bool,
    pub line_duty: bool,
    pub primary_weapon_exists: bool,
    pub never_use: bool,
    pub suicide: bool,
    pub spawner: bool,
    pub area_fire: bool,
    pub damage: i32,
    pub projectile_anti_ground: bool,
    pub warhead_known: bool,
    pub special_warhead: bool,
    pub medium_multiplier: f64,
    pub heavy_multiplier: f64,
    pub burst: i32,
    pub rate_of_fire: i32,
}

/// Conservative direct-fire quality for an ordinary ground line vehicle.
pub fn line_quality(f: LineVehicleFacts) -> i32 {
    if !f.is_vehicle || f.naval || f.balloon_hover || f.jumpjet || f.flies
        || f.gunner || f.strength < 200 || f.speed <= 0 || f.resource_gatherer
        || f.spawned || !f.combat_unit || !f.line_duty || !f.primary_weapon_exists
        || f.never_use || f.suicide || f.spawner || f.area_fire || f.damage <= 0
        || !f.projectile_anti_ground || !f.warhead_known || f.special_warhead
    {
        return 0;
    }
    let multiplier = f.medium_multiplier.max(f.heavy_multiplier);
    if !multiplier.is_finite() || multiplier < 0.35 { return 0; }
    let damage = (f64::from(f.damage) * multiplier).clamp(0.0, 8_000.0) as i32;
    damage.saturating_mul(f.burst.max(1)).saturating_mul(90) / f.rate_of_fire.max(15)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MobilizationCandidate {
    pub type_id: i64,
    pub cost: i32,
    pub quality: i32,
    pub strength: i32,
    pub native_available: bool,
}

impl MobilizationCandidate {
    fn eligible(self) -> bool {
        self.native_available && self.cost > 0 && self.quality > 0 && self.strength > 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MobilizationState {
    pub active: bool,
    pub completed: bool,
    pub last_sample: Option<u64>,
    pub vehicle_floor: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MobilizationObservation<'a> {
    pub now: u64,
    pub enforce_opening_wave: bool,
    pub production_enabled: bool,
    pub yards: usize,
    pub ready_vehicle_count: usize,
    pub ready_vehicle_points: i32,
    pub operational_ground_factory: bool,
    pub candidates: &'a [MobilizationCandidate],
}

/// Sample the opening wave at the native cadence. The default feature policy
/// remains disabled, but the complete bounded state machine is retained for a
/// controlled host-side experiment.
pub fn observe_mobilization(
    mut state: MobilizationState,
    observation: MobilizationObservation<'_>,
) -> MobilizationState {
    if !observation.enforce_opening_wave {
        state.active = false;
        state.vehicle_floor = None;
        state.completed = true;
        return state;
    }
    if !observation.production_enabled || observation.yards == 0 {
        state.active = false;
        state.vehicle_floor = None;
        state.last_sample = None;
        return state;
    }
    if state.completed { return state; }
    if observation.now >= OPENING_LIMIT {
        state.active = false;
        state.completed = true;
        return state;
    }
    if state.last_sample.is_some_and(|at|
        observation.now.saturating_sub(at) < SAMPLE_PERIOD)
    {
        return state;
    }
    state.last_sample = Some(observation.now);
    if observation.ready_vehicle_count >= WAVE_VEHICLES
        && observation.ready_vehicle_points >= WAVE_POINTS
    {
        state.active = false;
        state.completed = true;
        return state;
    }
    state.vehicle_floor = observation.candidates.iter().copied()
        .filter(|candidate| candidate.eligible())
        .map(|candidate| candidate.cost)
        .min();
    state.active = !observation.operational_ground_factory || state.vehicle_floor.is_some();
    state
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReinforcementProvider {
    pub available: bool,
    pub cost: i32,
    pub grants_paradrop: bool,
}

/// Core infrastructure remains open during mobilization. Aircraft/Radar may
/// enter early only when the resolved provider grants repeatable reinforcement
/// and leaves two line vehicles funded.
pub fn mobilization_admits(
    state: MobilizationState,
    item: BuildPlanItem,
    free: i32,
    provider: Option<ReinforcementProvider>,
) -> bool {
    if !state.active { return true; }
    if matches!(item, BuildPlanItem::Power | BuildPlanItem::Refinery
        | BuildPlanItem::Barracks | BuildPlanItem::Weapons | BuildPlanItem::Defense)
    {
        return true;
    }
    let Some(floor) = state.vehicle_floor else { return false; };
    if !matches!(item, BuildPlanItem::Aircraft | BuildPlanItem::Radar) { return false; }
    provider.is_some_and(|candidate| candidate.available && candidate.grants_paradrop
        && free.saturating_sub(candidate.cost) >= floor.saturating_mul(2))
}

/// Pick an affordable legal first-wave vehicle by quality, durability, and
/// price, retaining the Legacy stable tie order.
pub fn choose_mobilization_vehicle(
    free: i32,
    candidates: &[MobilizationCandidate],
) -> Option<i64> {
    candidates.iter().copied()
        .filter(|candidate| candidate.eligible() && candidate.cost <= free)
        .max_by_key(|candidate| (
            i64::from(candidate.quality)
                .saturating_mul(i64::from(candidate.strength))
                .saturating_mul(1_000)
                / i64::from(candidate.cost),
            std::cmp::Reverse(candidate.cost),
            std::cmp::Reverse(candidate.type_id),
        ))
        .map(|candidate| candidate.type_id)
}
