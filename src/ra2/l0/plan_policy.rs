//! Ordered building-plan policy migrated from Legacy
//! `sim/strategy/assist/plan.rs`. Native census, rule gates, and candidate
//! queries are projected by the host.

use super::build_candidates::{available_core, CoreCandidateFacts, CoreGroup};
use super::defense::{defense_building_choice, DefensePolicyCandidate, DefensePolicyContext};
use super::expansion_policy::{choose_yard_maker_support, YardMakerSupportMaker};
use super::facility_policy::{naval_factory, FactoryCandidate};
use super::strategic_buildings::{choose_strategic_facility, StrategicFacilityCandidate};

pub const TECH_START_CREDITS: i32 = 1_000;
pub const SUPPORT_MIN_CREDITS: i32 = 4_000;
pub const SURPLUS_CREDITS: i32 = 12_000;
pub const SURPLUS_INCOME_PER_MINUTE: i32 = 2_400;
pub const TECH_RICH_START_CREDITS: i32 = 6_000;
pub const NAVAL_MIN_CREDITS: i32 = 6_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildPlanItem {
    Power,
    Refinery,
    Barracks,
    Weapons,
    Defense,
    Radar,
    Tech,
    Shipyard,
    Aircraft,
    Purifier,
    IndustrialPlant,
    RobotControl,
    SpySatellite,
    CloningVats,
    Repair,
    Support,
    Superweapon,
    SupportSuperweapon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildPlanGate {
    Always,
    HarvestersServed,
    Free(i32),
    Surplus,
    CanReplace,
    Tech,
    StrategicStrike,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildPlanStep {
    pub item: BuildPlanItem,
    pub want: usize,
    pub gate: BuildPlanGate,
}

/// The exact order and static targets of Legacy `STEPS`.
pub const BUILD_PLAN_STEPS: &[BuildPlanStep] = &[
    BuildPlanStep { item: BuildPlanItem::Power, want: 1, gate: BuildPlanGate::Always },
    BuildPlanStep { item: BuildPlanItem::Barracks, want: 1, gate: BuildPlanGate::Always },
    BuildPlanStep { item: BuildPlanItem::Refinery, want: 1, gate: BuildPlanGate::Always },
    BuildPlanStep { item: BuildPlanItem::Weapons, want: 1, gate: BuildPlanGate::Always },
    BuildPlanStep { item: BuildPlanItem::Aircraft, want: 1, gate: BuildPlanGate::Free(TECH_START_CREDITS) },
    BuildPlanStep { item: BuildPlanItem::Radar, want: 1, gate: BuildPlanGate::Free(TECH_START_CREDITS) },
    BuildPlanStep { item: BuildPlanItem::Tech, want: 1, gate: BuildPlanGate::Tech },
    BuildPlanStep { item: BuildPlanItem::Repair, want: 1, gate: BuildPlanGate::CanReplace },
    BuildPlanStep { item: BuildPlanItem::Shipyard, want: 1, gate: BuildPlanGate::Free(NAVAL_MIN_CREDITS) },
    BuildPlanStep { item: BuildPlanItem::Superweapon, want: 1, gate: BuildPlanGate::StrategicStrike },
    BuildPlanStep { item: BuildPlanItem::SupportSuperweapon, want: 2, gate: BuildPlanGate::StrategicStrike },
    BuildPlanStep { item: BuildPlanItem::Refinery, want: 3, gate: BuildPlanGate::HarvestersServed },
    BuildPlanStep { item: BuildPlanItem::Purifier, want: 1, gate: BuildPlanGate::Surplus },
    BuildPlanStep { item: BuildPlanItem::IndustrialPlant, want: 1, gate: BuildPlanGate::Surplus },
    BuildPlanStep { item: BuildPlanItem::RobotControl, want: 1, gate: BuildPlanGate::Surplus },
    BuildPlanStep { item: BuildPlanItem::SpySatellite, want: 1, gate: BuildPlanGate::Surplus },
    BuildPlanStep { item: BuildPlanItem::CloningVats, want: 1, gate: BuildPlanGate::Surplus },
    BuildPlanStep { item: BuildPlanItem::Defense, want: 2, gate: BuildPlanGate::CanReplace },
    BuildPlanStep { item: BuildPlanItem::Repair, want: 2, gate: BuildPlanGate::Surplus },
    BuildPlanStep { item: BuildPlanItem::Aircraft, want: 2, gate: BuildPlanGate::Surplus },
    BuildPlanStep { item: BuildPlanItem::Weapons, want: 3, gate: BuildPlanGate::Surplus },
    BuildPlanStep { item: BuildPlanItem::Barracks, want: 2, gate: BuildPlanGate::Surplus },
    BuildPlanStep { item: BuildPlanItem::Support, want: 1, gate: BuildPlanGate::Free(SUPPORT_MIN_CREDITS) },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildPlanOwnedCounts {
    pub power: usize,
    pub refinery: usize,
    pub barracks: usize,
    pub weapons: usize,
    pub defense: usize,
    pub radar: usize,
    pub tech: usize,
    pub shipyard: usize,
    pub aircraft: usize,
    pub purifier: usize,
    pub industrial_plant: usize,
    pub robot_control: usize,
    pub spy_satellite: usize,
    pub cloning_vats: usize,
    pub repair: usize,
    pub superweapon: usize,
    pub strategic_facility: usize,
}

impl BuildPlanOwnedCounts {
    pub fn for_item(self, item: BuildPlanItem) -> usize {
        match item {
            BuildPlanItem::Power => self.power,
            BuildPlanItem::Refinery => self.refinery,
            BuildPlanItem::Barracks => self.barracks,
            BuildPlanItem::Weapons => self.weapons,
            BuildPlanItem::Defense => self.defense,
            BuildPlanItem::Radar => self.radar,
            BuildPlanItem::Tech => self.tech,
            BuildPlanItem::Shipyard => self.shipyard,
            BuildPlanItem::Aircraft => self.aircraft,
            BuildPlanItem::Purifier => self.purifier,
            BuildPlanItem::IndustrialPlant => self.industrial_plant,
            BuildPlanItem::RobotControl => self.robot_control,
            BuildPlanItem::SpySatellite => self.spy_satellite,
            BuildPlanItem::CloningVats => self.cloning_vats,
            BuildPlanItem::Repair => self.repair,
            BuildPlanItem::Support => 0,
            BuildPlanItem::Superweapon => self.superweapon,
            BuildPlanItem::SupportSuperweapon => self.strategic_facility,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildPlanTargets {
    pub refineries: usize,
    pub barracks: usize,
    pub weapons: usize,
    pub repair: usize,
    pub aircraft: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildPlanContext<'a> {
    pub admitted_items: &'a [BuildPlanItem],
    pub free: i32,
    pub income_rate: Option<i32>,
    pub yards: usize,
    pub refineries: usize,
    pub harvesters: usize,
    pub alternate_income: bool,
    pub harvesters_served: bool,
    pub fighters: usize,
    pub can_replace_units: bool,
    pub superweapons_enabled: bool,
    pub local_enemies_near_base: usize,
    pub targets: BuildPlanTargets,
    pub owned: BuildPlanOwnedCounts,
}

impl BuildPlanContext<'_> {
    pub fn item_admitted(self, item: BuildPlanItem) -> bool {
        self.admitted_items.contains(&item)
    }

    pub fn operational_economy(self) -> bool {
        self.refineries > 0 && self.harvesters > 0
    }

    fn gate_open(self, gate: BuildPlanGate) -> bool {
        if (self.refineries == 0 || self.harvesters == 0)
            && !self.alternate_income
            && gate != BuildPlanGate::Always
        {
            return false;
        }
        match gate {
            BuildPlanGate::Always => true,
            BuildPlanGate::HarvestersServed => self.operational_economy() && self.harvesters_served,
            BuildPlanGate::Free(amount) => self.free >= amount,
            BuildPlanGate::Surplus => self.free >= SURPLUS_CREDITS
                || self.income_rate.is_some_and(|rate| rate >= SURPLUS_INCOME_PER_MINUTE),
            BuildPlanGate::CanReplace => self.can_replace_units,
            BuildPlanGate::Tech => self.free >= TECH_START_CREDITS && self.tech_force_ready(),
            BuildPlanGate::StrategicStrike => self.superweapons_enabled
                && self.yards > 0 && self.refineries > 0 && self.harvesters > 0
                && (self.free > 0 || self.income_rate.is_some_and(|rate| rate > 0)),
        }
    }

    fn tech_force_ready(self) -> bool {
        (self.operational_economy() || self.alternate_income)
            && (self.fighters >= 6 || self.free >= TECH_RICH_START_CREDITS && self.fighters >= 3)
    }

    pub fn target_count(self, step: BuildPlanStep) -> usize {
        match step.item {
            BuildPlanItem::Defense if (self.refineries == 0 || self.harvesters == 0)
                && !self.alternate_income => 0,
            BuildPlanItem::Defense => step.want + self.local_enemies_near_base.div_ceil(6),
            BuildPlanItem::Refinery if step.want > 1 => self.targets.refineries.max(1),
            BuildPlanItem::Barracks if step.want > 1 => self.targets.barracks.max(1),
            BuildPlanItem::Weapons if step.want > 1 => self.targets.weapons.max(1),
            BuildPlanItem::Repair if step.want > 1 => self.targets.repair.max(1),
            BuildPlanItem::Aircraft if step.want > 1 => self.targets.aircraft.max(1),
            BuildPlanItem::SupportSuperweapon => usize::MAX,
            _ => step.want,
        }
    }

    fn gate_bypass_for_extra_capacity(self, step: BuildPlanStep) -> bool {
        step.want > 1
            && self.operational_economy()
            && matches!(step.item,
                BuildPlanItem::Refinery | BuildPlanItem::Barracks | BuildPlanItem::Weapons
                    | BuildPlanItem::Repair | BuildPlanItem::Aircraft)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedPlanCandidate {
    pub item: BuildPlanItem,
    pub type_id: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildPlanChoice {
    pub step_index: usize,
    pub item: BuildPlanItem,
    pub type_id: i64,
}

fn chosen_for(step_index: usize, step: BuildPlanStep,
    candidates: &[ResolvedPlanCandidate]) -> Option<BuildPlanChoice> {
    candidates.iter().find(|candidate| candidate.item == step.item).map(|candidate|
        BuildPlanChoice { step_index, item: step.item, type_id: candidate.type_id })
}

/// Mirrors Legacy's hold-aware list. A valid hold is considered before gates;
/// otherwise the first admitted, open, still-short step with a resolved native
/// candidate wins.
pub fn choose_build_plan_step(
    context: BuildPlanContext<'_>,
    candidates: &[ResolvedPlanCandidate],
    held_step: Option<usize>,
) -> Option<BuildPlanChoice> {
    if let Some(index) = held_step {
        if let Some(&step) = BUILD_PLAN_STEPS.get(index) {
            let item_economy_ok = context.operational_economy()
                || context.alternate_income
                || matches!(step.item, BuildPlanItem::Power | BuildPlanItem::Refinery
                    | BuildPlanItem::Weapons | BuildPlanItem::Barracks);
            let size_ok = step.want <= 1 || context.operational_economy()
                || step.item == BuildPlanItem::SupportSuperweapon;
            if context.item_admitted(step.item)
                && item_economy_ok
                && size_ok
                && context.owned.for_item(step.item) < context.target_count(step)
            {
                if let Some(choice) = chosen_for(index, step, candidates) { return Some(choice); }
            }
        }
    }

    BUILD_PLAN_STEPS.iter().copied().enumerate().find_map(|(index, step)| {
        if !context.item_admitted(step.item) { return None; }
        let gate_open = context.gate_bypass_for_extra_capacity(step) || context.gate_open(step.gate);
        if !gate_open || context.owned.for_item(step.item) >= context.target_count(step) {
            return None;
        }
        chosen_for(index, step, candidates)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanTypeCandidate {
    pub type_id: i64,
    pub is_building: bool,
    pub house_owns: bool,
    pub native_admitted: bool,
    pub role_matches: bool,
    pub is_aircraft_factory: bool,
    pub cost: i32,
    pub native_order: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanCandidatePool<'a> {
    pub preferred_type_id: Option<i64>,
    pub core_candidates: &'a [CoreCandidateFacts],
    pub class_candidates: &'a [PlanTypeCandidate],
    /// Native list order: configured shipyard types, then naval factories.
    pub naval_candidates: &'a [FactoryCandidate],
    pub defense_base_candidates: &'a [DefensePolicyCandidate],
    pub defense_class_candidates: &'a [DefensePolicyCandidate],
    pub defense_context: DefensePolicyContext,
    pub strategic_candidates: &'a [StrategicFacilityCandidate],
    pub usable_yard_maker_exists: bool,
    /// Makers remain in native vehicle order; each prerequisite slice remains
    /// in that maker's native prerequisite order.
    pub yard_maker_support_candidates: &'a [YardMakerSupportMaker<'a>],
    pub refineries: usize,
    pub harvesters: usize,
}

fn admitted_class_candidate(candidate: &PlanTypeCandidate) -> bool {
    candidate.is_building && candidate.house_owns && candidate.native_admitted
}

fn core_group(item: BuildPlanItem) -> Option<CoreGroup> {
    match item {
        BuildPlanItem::Power => Some(CoreGroup::Power),
        BuildPlanItem::Refinery => Some(CoreGroup::Proc),
        BuildPlanItem::Barracks => Some(CoreGroup::Barracks),
        BuildPlanItem::Weapons => Some(CoreGroup::Factory),
        BuildPlanItem::Radar => Some(CoreGroup::Radar),
        BuildPlanItem::Tech => Some(CoreGroup::Tech),
        _ => None,
    }
}

/// Migrates `pick_available`'s type-selection layer. The host projects rule
/// arrays and native facts in order; this function applies the Legacy core,
/// defense, strategic, yard-maker support, naval, aircraft, and role policies.
pub fn choose_plan_type(item: BuildPlanItem, pool: PlanCandidatePool<'_>) -> Option<i64> {
    if let Some(group) = core_group(item) {
        if item == BuildPlanItem::Tech {
            if let Some(preferred) = pool.preferred_type_id.filter(|id|
                pool.class_candidates.iter().any(|candidate|
                    candidate.type_id == *id && admitted_class_candidate(candidate)))
            {
                return Some(preferred);
            }
        }
        return available_core(pool.core_candidates, group);
    }

    match item {
        BuildPlanItem::Shipyard => {
            if pool.refineries < 2 || pool.harvesters < 2 { return None; }
            return naval_factory(pool.naval_candidates);
        }
        BuildPlanItem::Defense => {
            return defense_building_choice(pool.defense_base_candidates,
                pool.defense_class_candidates, pool.defense_context);
        }
        BuildPlanItem::Support => {
            return choose_yard_maker_support(pool.usable_yard_maker_exists,
                pool.yard_maker_support_candidates);
        }
        BuildPlanItem::Superweapon => {
            return choose_strategic_facility(pool.strategic_candidates, true);
        }
        BuildPlanItem::SupportSuperweapon => {
            return choose_strategic_facility(pool.strategic_candidates, false);
        }
        _ => {}
    }
    if let Some(preferred) = pool.preferred_type_id.filter(|id|
        pool.class_candidates.iter().any(|candidate|
            candidate.type_id == *id && admitted_class_candidate(candidate)))
    {
        return Some(preferred);
    }
    if item == BuildPlanItem::Aircraft {
        return pool.class_candidates.iter().filter(|candidate|
            admitted_class_candidate(candidate) && candidate.is_aircraft_factory)
            .min_by_key(|candidate| candidate.native_order)
            .map(|candidate| candidate.type_id);
    }
    let supports_role_fallback = matches!(item,
        BuildPlanItem::Purifier | BuildPlanItem::IndustrialPlant | BuildPlanItem::CloningVats
            | BuildPlanItem::SpySatellite | BuildPlanItem::Repair | BuildPlanItem::RobotControl);
    if !supports_role_fallback { return None; }
    pool.class_candidates.iter().filter(|candidate|
        admitted_class_candidate(candidate) && candidate.role_matches)
        .min_by_key(|candidate| (candidate.cost, candidate.type_id))
        .map(|candidate| candidate.type_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::defense::Armed;

    const ADMITTED: &[BuildPlanItem] = &[
        BuildPlanItem::Power, BuildPlanItem::Refinery, BuildPlanItem::Barracks,
        BuildPlanItem::Weapons, BuildPlanItem::Defense, BuildPlanItem::Radar,
        BuildPlanItem::Tech, BuildPlanItem::Shipyard, BuildPlanItem::Aircraft,
        BuildPlanItem::Purifier, BuildPlanItem::IndustrialPlant, BuildPlanItem::RobotControl,
        BuildPlanItem::SpySatellite, BuildPlanItem::CloningVats, BuildPlanItem::Repair,
        BuildPlanItem::Support, BuildPlanItem::Superweapon, BuildPlanItem::SupportSuperweapon,
    ];

    fn context() -> BuildPlanContext<'static> {
        BuildPlanContext {
            admitted_items: ADMITTED,
            free: 20_000,
            income_rate: Some(2_400),
            yards: 1,
            refineries: 2,
            harvesters: 2,
            alternate_income: false,
            harvesters_served: true,
            fighters: 6,
            can_replace_units: true,
            superweapons_enabled: true,
            local_enemies_near_base: 0,
            targets: BuildPlanTargets {
                refineries: 2, barracks: 2, weapons: 3, repair: 2, aircraft: 2,
            },
            owned: BuildPlanOwnedCounts::default(),
        }
    }

    fn choice(item: BuildPlanItem, type_id: i64) -> ResolvedPlanCandidate {
        ResolvedPlanCandidate { item, type_id }
    }

    fn class_candidate(type_id: i64, cost: i32, native_order: usize) -> PlanTypeCandidate {
        PlanTypeCandidate {
            type_id, is_building: true, house_owns: true, native_admitted: true,
            role_matches: true, is_aircraft_factory: false, cost, native_order,
        }
    }

    fn pool<'a>(
        preferred_type_id: Option<i64>,
        core_candidates: &'a [CoreCandidateFacts],
        class_candidates: &'a [PlanTypeCandidate],
        refineries: usize,
        harvesters: usize,
    ) -> PlanCandidatePool<'a> {
        PlanCandidatePool {
            preferred_type_id,
            core_candidates,
            class_candidates,
            naval_candidates: &[],
            defense_base_candidates: &[],
            defense_class_candidates: &[],
            defense_context: DefensePolicyContext::default(),
            strategic_candidates: &[],
            usable_yard_maker_exists: false,
            yard_maker_support_candidates: &[],
            refineries,
            harvesters,
        }
    }

    #[test]
    fn plan_table_keeps_the_legacy_order_and_distinct_repeated_steps() {
        assert_eq!(BUILD_PLAN_STEPS.len(), 23);
        assert_eq!(BUILD_PLAN_STEPS[0].item, BuildPlanItem::Power);
        assert_eq!(BUILD_PLAN_STEPS[1].item, BuildPlanItem::Barracks);
        assert_eq!(BUILD_PLAN_STEPS[2].item, BuildPlanItem::Refinery);
        assert_eq!(BUILD_PLAN_STEPS[6].item, BuildPlanItem::Tech);
        assert_eq!(BUILD_PLAN_STEPS[8].item, BuildPlanItem::Shipyard);
        assert_eq!(BUILD_PLAN_STEPS[11].item, BuildPlanItem::Refinery);
        assert_eq!(BUILD_PLAN_STEPS[20].item, BuildPlanItem::Weapons);
        assert_eq!(BUILD_PLAN_STEPS[22].item, BuildPlanItem::Support);
    }

    #[test]
    fn held_step_survives_a_closed_gate_but_still_needs_candidate_and_headroom() {
        let mut cx = context();
        cx.free = 0;
        let step = BUILD_PLAN_STEPS.iter().position(|step|
            step.item == BuildPlanItem::Aircraft && step.want == 2).unwrap();
        let candidates = [choice(BuildPlanItem::Aircraft, 41)];
        assert_eq!(choose_build_plan_step(cx, &candidates, Some(step)), Some(BuildPlanChoice {
            step_index: step, item: BuildPlanItem::Aircraft, type_id: 41,
        }));
        cx.owned.aircraft = 2;
        assert_eq!(choose_build_plan_step(cx, &candidates, Some(step)), None);
        cx.owned.aircraft = 0;
        cx.admitted_items = &[];
        assert_eq!(choose_build_plan_step(cx, &candidates, Some(step)), None);
    }

    #[test]
    fn unheld_selection_obeys_gate_and_extra_capacity_bypass() {
        let mut cx = context();
        cx.free = 0;
        cx.income_rate = None;
        cx.owned.weapons = 1;
        cx.admitted_items = &[BuildPlanItem::Purifier, BuildPlanItem::Weapons];
        let candidates = [choice(BuildPlanItem::Purifier, 12), choice(BuildPlanItem::Weapons, 13)];
        // The ordinary surplus purchase stays closed; the measured extra-factory
        // target can proceed while the economy is operational.
        assert_eq!(choose_build_plan_step(cx, &candidates, None), Some(BuildPlanChoice {
            step_index: 20, item: BuildPlanItem::Weapons, type_id: 13,
        }));
        cx.harvesters = 0;
        assert_eq!(choose_build_plan_step(cx, &candidates, None), None);
    }

    #[test]
    fn dynamic_targets_keep_defense_economy_and_capacity_rules() {
        let mut cx = context();
        let defense = BUILD_PLAN_STEPS[17];
        cx.local_enemies_near_base = 13;
        assert_eq!(cx.target_count(defense), 5);
        cx.refineries = 0;
        assert_eq!(cx.target_count(defense), 0);
        let extra_refinery = BUILD_PLAN_STEPS[11];
        assert_eq!(cx.target_count(extra_refinery), 2);
        let support_sw = BUILD_PLAN_STEPS[10];
        assert_eq!(cx.target_count(support_sw), usize::MAX);
    }

    #[test]
    fn technology_and_strategic_gates_keep_cash_and_force_thresholds() {
        let mut cx = context();
        assert!(cx.gate_open(BuildPlanGate::Tech));
        cx.free = 5_999;
        cx.fighters = 3;
        assert!(!cx.gate_open(BuildPlanGate::Tech));
        cx.fighters = 6;
        assert!(cx.gate_open(BuildPlanGate::Tech));
        cx.free = 0;
        cx.income_rate = Some(1);
        assert!(cx.gate_open(BuildPlanGate::StrategicStrike));
        cx.superweapons_enabled = false;
        assert!(!cx.gate_open(BuildPlanGate::StrategicStrike));
    }

    #[test]
    fn core_selection_uses_native_candidate_policy_and_tech_preference() {
        let core = [
            CoreCandidateFacts {
                type_id: 1,
                role: super::super::build_candidates::CoreTypeFacts {
                    is_building: true, positive_power: true, resource_destination: false,
                    factory: super::super::build_candidates::FactoryKind::None,
                    naval: false, configured_shipyard: false,
                },
                is_preferred_type: true, is_group_prerequisite: false,
                native_can_build: false, producer_available: true, available: true, owned_count: 0,
            },
            CoreCandidateFacts {
                type_id: 2,
                role: super::super::build_candidates::CoreTypeFacts {
                    is_building: true, positive_power: true, resource_destination: false,
                    factory: super::super::build_candidates::FactoryKind::None,
                    naval: false, configured_shipyard: false,
                },
                is_preferred_type: false, is_group_prerequisite: true,
                native_can_build: true, producer_available: true, available: true, owned_count: 0,
            },
        ];
        let lab = class_candidate(9, 2_000, 0);
        assert_eq!(choose_plan_type(BuildPlanItem::Power, pool(None, &core, &[], 0, 0)), Some(2));
        assert_eq!(choose_plan_type(BuildPlanItem::Tech, pool(Some(9), &core, &[lab], 0, 0)), Some(9));
    }

    #[test]
    fn shipyard_requires_two_bays_and_aircraft_fallback_keeps_native_order() {
        let mut first = class_candidate(31, 1_000, 1);
        first.is_aircraft_factory = true;
        let mut earlier = class_candidate(30, 1_100, 0);
        earlier.is_aircraft_factory = true;
        let candidates = [first, earlier];
        let naval = [FactoryCandidate {
            type_id: 40,
            domain: super::super::facility_policy::FactoryDomain::NavalUnit,
            is_building: true,
            house_owns: true,
            already_owned: false,
            can_build: true,
            producer_available: true,
            naval_site_exists: true,
            available: true,
        }];
        let mut choice_pool = pool(None, &[], &candidates, 1, 2);
        choice_pool.naval_candidates = &naval;
        assert_eq!(choose_plan_type(BuildPlanItem::Shipyard, choice_pool), None);
        assert_eq!(choose_plan_type(BuildPlanItem::Aircraft, choice_pool), Some(30));
        choice_pool.refineries = 2;
        assert_eq!(choose_plan_type(BuildPlanItem::Shipyard, choice_pool), Some(40));
    }

    #[test]
    fn generic_role_fallback_picks_cheapest_legal_candidate() {
        let candidates = [
            class_candidate(12, 2_000, 0),
            class_candidate(8, 1_000, 1),
            PlanTypeCandidate { type_id: 3, house_owns: false, cost: 1, ..class_candidate(3, 1, 2) },
        ];
        assert_eq!(choose_plan_type(BuildPlanItem::Purifier, pool(None, &[], &candidates, 0, 0)), Some(8));
    }

    #[test]
    fn specialized_plan_items_call_defense_strategic_and_yard_support_policies() {
        let defenses = [DefensePolicyCandidate {
            type_id: 7,
            armed: Armed { anti_air: true, anti_ground: true, range_cells: 5 },
            cost: 1_500,
            eligible: true,
            ..DefensePolicyCandidate::default()
        }];
        let strategic = [
            StrategicFacilityCandidate {
                type_id: 8, missing_power_count: 3, grants_strike: true,
                damages_base: false, available: true, already_owned: false,
                in_production: false, producer_available: true, cost: 2_000,
            },
            StrategicFacilityCandidate {
                type_id: 9, missing_power_count: 1, grants_strike: true,
                damages_base: true, available: true, already_owned: false,
                in_production: false, producer_available: true, cost: 3_000,
            },
        ];
        let support_reqs = [super::super::expansion_policy::YardMakerSupportPrerequisite {
            type_id: 11, already_owned: false, native_can_build: true,
            producer_available: true,
        }];
        let makers = [YardMakerSupportMaker {
            eligible_maker: true, prerequisites: &support_reqs,
        }];
        let mut choice_pool = pool(None, &[], &[], 2, 2);
        choice_pool.defense_base_candidates = &defenses;
        choice_pool.defense_context.enemy_air = true;
        choice_pool.strategic_candidates = &strategic;
        choice_pool.yard_maker_support_candidates = &makers;
        assert_eq!(choose_plan_type(BuildPlanItem::Defense, choice_pool), Some(7));
        assert_eq!(choose_plan_type(BuildPlanItem::Superweapon, choice_pool), Some(9));
        assert_eq!(choose_plan_type(BuildPlanItem::SupportSuperweapon, choice_pool), Some(9));
        assert_eq!(choose_plan_type(BuildPlanItem::Support, choice_pool), Some(11));
    }
}
