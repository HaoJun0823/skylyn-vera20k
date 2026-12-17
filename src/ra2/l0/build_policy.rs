//! Pure building/economic admission rules migrated from Legacy `assist/build.rs`.
//! The host resolves live production lines, census and RuleSet flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildQueue {
    Building,
    Defense,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueueSnapshot {
    pub product: bool,
    pub queued: usize,
    pub ready: bool,
    pub proposed: bool,
}

impl QueueSnapshot {
    pub fn busy(self) -> bool {
        self.product || self.queued > 0 || self.ready || self.proposed
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildQueues {
    pub building: QueueSnapshot,
    pub defense: QueueSnapshot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildAdmission {
    Building,
    Defense,
    BothBusy,
    RequestedQueueBusy,
}

impl BuildQueues {
    /// Mirrors the independent native Building and Defense strips. A busy
    /// defense queue must not block the main building queue, and vice versa.
    pub fn admission(self, requested: BuildQueue) -> BuildAdmission {
        let requested_busy = match requested {
            BuildQueue::Building => self.building.busy(),
            BuildQueue::Defense => self.defense.busy(),
        };
        if self.building.busy() && self.defense.busy() {
            BuildAdmission::BothBusy
        } else if requested_busy {
            BuildAdmission::RequestedQueueBusy
        } else {
            match requested {
                BuildQueue::Building => BuildAdmission::Building,
                BuildQueue::Defense => BuildAdmission::Defense,
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IncomeInvestmentFacts {
    pub yards: usize,
    pub refineries: usize,
    pub harvesters: usize,
    pub under_attack: bool,
    pub recovering_income: bool,
    pub power_short: bool,
    pub power_blackout: bool,
    pub local_air_emergency: bool,
}

/// Conservative gate at the start of Legacy `income_investment`.
/// The later candidate-specific funding, screen, ore and production-line
/// checks remain separate decisions and must still be applied by the host.
pub fn income_investment_allowed(f: IncomeInvestmentFacts) -> bool {
    f.yards > 0 && f.refineries > 0 && f.harvesters > 0
        && !f.under_attack && !f.recovering_income && !f.power_short
        && !f.power_blackout && !f.local_air_emergency
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StructureInvestmentTraits {
    pub ore_purifier: bool,
    pub factory_plant: bool,
    pub cloning: bool,
    pub power_core: bool,
    pub refinery_core: bool,
    pub weapons_core: bool,
    pub radar_core: bool,
    pub tech_core: bool,
}

/// Legacy `earns_its_keep`: these structures are exempt from the ordinary
/// harvester reserve because they provide power, income, production or tech.
pub fn earns_its_keep(t: StructureInvestmentTraits) -> bool {
    t.ore_purifier || t.factory_plant || t.cloning || t.power_core
        || t.refinery_core || t.weapons_core || t.radar_core || t.tech_core
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncomeChoiceKind {
    Purifier,
    IndustrialPlant,
    CloningVats,
    Refinery,
    Harvester,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IncomeCandidate {
    pub type_id: i64,
    pub kind: IncomeChoiceKind,
    pub price: i32,
    pub extra_power_price: i32,
    pub power_type_id: Option<i64>,
    pub benefit: i64,
    pub ready: bool,
    pub already_owned: bool,
    pub already_in_production: bool,
    pub tech_allowed: bool,
    pub producer_available: bool,
}

impl IncomeCandidate {
    fn admissible(self) -> bool {
        self.ready && !self.already_owned && !self.already_in_production
            && self.tech_allowed && self.producer_available && self.price > 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IncomeInvestmentContext {
    pub yards: usize,
    pub refineries: usize,
    pub harvesters: usize,
    pub target_refineries: usize,
    pub target_harvesters: usize,
    pub available_fighters: usize,
    pub healthy_ground_hulls: usize,
    pub free_cash: i32,
    pub income_rate: Option<i32>,
    pub vehicle_floor: i32,
    pub under_attack: bool,
    pub recovering_income: bool,
    pub recovering_under_fire: bool,
    pub emergency_spending: bool,
    pub rebuilding_force: bool,
    pub mobilizing: bool,
    pub power_short: bool,
    pub power_blackout: bool,
    pub local_air_emergency: bool,
    pub building_queue_busy: bool,
    pub vehicle_queue_busy: bool,
    pub active_reservation: Option<i64>,
}

/// Selects one income investment in Legacy order: best justified capital
/// investment (when at least two miners exist or no next miner is admissible),
/// then an additional refinery, then the next harvester. This pure selector
/// receives candidate-specific benefit projections from the native adapter.
pub fn income_investment_choice(
    context: IncomeInvestmentContext,
    candidates: &[IncomeCandidate],
) -> Option<IncomeCandidate> {
    if context.yards == 0 || context.refineries == 0 || context.harvesters == 0
        || context.under_attack || context.recovering_income || context.power_short
        || context.power_blackout || context.local_air_emergency
    { return None; }

    let screen = context.available_fighters >= 4 || context.healthy_ground_hulls >= 2;
    let rate = context.income_rate.unwrap_or(0);
    let mut free = context.free_cash;
    if context.harvesters >= 2 && context.available_fighters >= 4
        && context.income_rate.is_none_or(|r| r < 1200)
    {
        free = free.saturating_sub(
            context.vehicle_floor.saturating_mul(2).min(free.max(0))
        );
    }

    let miner = if context.harvesters < context.target_harvesters && !context.vehicle_queue_busy {
        candidates.iter().copied().find(|c| c.kind == IncomeChoiceKind::Harvester
            && c.admissible()
            && (screen || (context.harvesters == 1
                && free >= c.price.saturating_add(context.vehicle_floor.max(700)))))
    } else { None };

    let capital = if context.harvesters >= 2 || miner.is_none() {
        if context.income_rate.is_none_or(|r| r <= 0)
            || context.harvesters == 0 || context.refineries == 0
            || context.emergency_spending || context.recovering_under_fire
            || context.rebuilding_force || context.mobilizing
        { None } else {
            candidates.iter().copied().filter(|c| matches!(c.kind,
                IncomeChoiceKind::Purifier | IncomeChoiceKind::IndustrialPlant
                    | IncomeChoiceKind::CloningVats))
                .filter(|c| c.admissible())
                .filter(|c| context.active_reservation.is_none_or(|id|
                    id == c.type_id || c.power_type_id == Some(id)))
                .filter(|c| {
                    let total = c.price.saturating_add(c.extra_power_price.max(0));
                    i64::from(total).saturating_sub(i64::from(free))
                        <= i64::from(rate).saturating_mul(2)
                        && c.benefit > 0
                        && c.benefit.saturating_mul(2) >= i64::from(total)
                })
                .max_by_key(|c| {
                    let total = c.price.saturating_add(c.extra_power_price.max(0)).max(1);
                    (c.benefit.saturating_mul(1000) / i64::from(total),
                        std::cmp::Reverse(c.price), std::cmp::Reverse(c.type_id))
                })
        }
    } else { None };

    if let Some(choice) = capital { return Some(choice); }
    if screen && context.refineries < context.target_refineries {
        if let Some(choice) = candidates.iter().copied().find(|c|
            c.kind == IncomeChoiceKind::Refinery && c.admissible()) {
            return Some(choice);
        }
    }
    // A busy production strip does not erase the investment intention: the
    // caller's income bank may reserve funds while that independent line waits.
    miner
}

#[cfg(test)]
mod tests {
    use super::*;


    fn income_context() -> IncomeInvestmentContext {
        IncomeInvestmentContext {
            yards: 1, refineries: 1, harvesters: 2,
            target_refineries: 2, target_harvesters: 3,
            available_fighters: 4, healthy_ground_hulls: 2,
            free_cash: 5000, income_rate: Some(1000), vehicle_floor: 700,
            ..Default::default()
        }
    }

    fn income_candidate(id: i64, kind: IncomeChoiceKind, price: i32, benefit: i64) -> IncomeCandidate {
        IncomeCandidate { type_id: id, kind, price, extra_power_price: 0,
            power_type_id: None, benefit, ready: true, already_owned: false, already_in_production: false,
            tech_allowed: true, producer_available: true }
    }

    #[test]
    fn income_investment_prioritizes_justified_capital_then_refinery_then_harvester() {
        let candidates = [
            income_candidate(1, IncomeChoiceKind::Refinery, 1800, 0),
            income_candidate(2, IncomeChoiceKind::Harvester, 1000, 0),
            income_candidate(3, IncomeChoiceKind::IndustrialPlant, 2500, 1800),
        ];
        assert_eq!(income_investment_choice(income_context(), &candidates).map(|c| c.type_id), Some(3));
        let without_capital = &candidates[..2];
        assert_eq!(income_investment_choice(income_context(), without_capital).map(|c| c.type_id), Some(1));
        let no_refinery_target = IncomeInvestmentContext { target_refineries: 1, ..income_context() };
        assert_eq!(income_investment_choice(no_refinery_target, without_capital).map(|c| c.type_id), Some(2));
    }

    #[test]
    fn income_investment_blocks_when_any_recovery_or_emergency_gate_is_active() {
        let c = income_context();
        let candidate = [income_candidate(3, IncomeChoiceKind::IndustrialPlant, 2500, 1800)];
        for blocked in [
            IncomeInvestmentContext { under_attack: true, ..c },
            IncomeInvestmentContext { recovering_income: true, ..c },
            IncomeInvestmentContext { power_short: true, ..c },
            IncomeInvestmentContext { power_blackout: true, ..c },
            IncomeInvestmentContext { local_air_emergency: true, ..c },
            IncomeInvestmentContext { mobilizing: true, ..c },
            IncomeInvestmentContext { recovering_under_fire: true, ..c },
            IncomeInvestmentContext { emergency_spending: true, ..c },
            IncomeInvestmentContext { rebuilding_force: true, ..c },
        ] {
            assert_eq!(income_investment_choice(blocked, &candidate), None);
        }
    }

    #[test]
    fn capital_investment_obeys_payback_and_two_income_rate_horizon() {
        let c = income_context();
        let refinery = income_candidate(9, IncomeChoiceKind::Refinery, 1800, 0);
        let too_little_benefit = [income_candidate(4, IncomeChoiceKind::Purifier, 3000, 1000), refinery];
        assert_eq!(income_investment_choice(c, &too_little_benefit).map(|c| c.kind),
            Some(IncomeChoiceKind::Refinery));
        let beyond_horizon = [income_candidate(4, IncomeChoiceKind::Purifier, 9000, 9000), refinery];
        assert_eq!(income_investment_choice(c, &beyond_horizon).map(|c| c.kind),
            Some(IncomeChoiceKind::Refinery));
    }

    #[test]
    fn candidate_readiness_ownership_producer_and_reservation_are_enforced() {
        let c = income_context();
        let mut bad = income_candidate(5, IncomeChoiceKind::IndustrialPlant, 2000, 4000);
        bad.ready = false;
        let mut owned = income_candidate(6, IncomeChoiceKind::Purifier, 2000, 4000);
        owned.already_owned = true;
        let mut no_producer = income_candidate(7, IncomeChoiceKind::CloningVats, 2000, 4000);
        no_producer.producer_available = false;
        let refinery = income_candidate(9, IncomeChoiceKind::Refinery, 1800, 0);
        assert_eq!(income_investment_choice(c, &[bad, owned, no_producer, refinery]).map(|c| c.kind),
            Some(IncomeChoiceKind::Refinery));
    }

    #[test]
    fn vehicle_floor_is_reserved_before_optional_investment_and_first_miner_needs_screen() {
        let mut c = income_context();
        c.harvesters = 2;
        c.target_refineries = 1;
        c.free_cash = 2000;
        c.vehicle_floor = 900;
        let miner = income_candidate(8, IncomeChoiceKind::Harvester, 1000, 0);
        assert_eq!(income_investment_choice(c, &[miner]).map(|c| c.type_id), Some(8));
        c.harvesters = 1;
        c.available_fighters = 0;
        c.healthy_ground_hulls = 0;
        c.free_cash = 1000;
        assert_eq!(income_investment_choice(c, &[miner]), None);
    }


    #[test]
    fn active_income_reservation_accepts_investment_or_its_power_prerequisite() {
        let c = income_context();
        let mut investment = income_candidate(10, IncomeChoiceKind::Purifier, 2000, 5000);
        investment.extra_power_price = 1000;
        investment.power_type_id = Some(11);
        let context = IncomeInvestmentContext { active_reservation: Some(11), ..c };
        assert_eq!(income_investment_choice(context, &[investment]).map(|c| c.type_id), Some(10));
        let wrong = IncomeInvestmentContext { active_reservation: Some(99), ..c };
        let refinery = income_candidate(12, IncomeChoiceKind::Refinery, 1800, 0);
        assert_eq!(income_investment_choice(wrong, &[investment, refinery]).map(|c| c.kind),
            Some(IncomeChoiceKind::Refinery));
    }

    #[test]
    fn busy_line_keeps_intention_available_for_income_bank_saving() {
        let c = IncomeInvestmentContext {
            building_queue_busy: true, vehicle_queue_busy: true,
            ..income_context()
        };
        let candidates = [income_candidate(12, IncomeChoiceKind::Refinery, 1800, 0)];
        assert_eq!(income_investment_choice(c, &candidates).map(|c| c.type_id), Some(12));
    }

    #[test]
    fn building_and_defense_queues_are_independent() {
        let queues = BuildQueues {
            building: QueueSnapshot { product: true, ..Default::default() },
            defense: QueueSnapshot::default(),
        };
        assert_eq!(queues.admission(BuildQueue::Building), BuildAdmission::RequestedQueueBusy);
        assert_eq!(queues.admission(BuildQueue::Defense), BuildAdmission::Defense);
    }

    #[test]
    fn ready_and_proposed_work_keep_their_own_queue_busy() {
        let queues = BuildQueues {
            building: QueueSnapshot { ready: true, ..Default::default() },
            defense: QueueSnapshot { proposed: true, ..Default::default() },
        };
        assert_eq!(queues.admission(BuildQueue::Building), BuildAdmission::BothBusy);
        assert_eq!(queues.admission(BuildQueue::Defense), BuildAdmission::BothBusy);
    }

    #[test]
    fn queued_work_blocks_duplicate_building_even_without_current_product() {
        let queues = BuildQueues {
            building: QueueSnapshot { queued: 1, ..Default::default() },
            defense: QueueSnapshot::default(),
        };
        assert_eq!(queues.admission(BuildQueue::Building), BuildAdmission::RequestedQueueBusy);
        assert_eq!(queues.admission(BuildQueue::Defense), BuildAdmission::Defense);
    }

    #[test]
    fn income_investment_requires_operational_economy_and_no_emergency() {
        let healthy = IncomeInvestmentFacts {
            yards: 1, refineries: 2, harvesters: 3, ..Default::default()
        };
        assert!(income_investment_allowed(healthy));
        assert!(!income_investment_allowed(IncomeInvestmentFacts { yards: 0, ..healthy }));
        assert!(!income_investment_allowed(IncomeInvestmentFacts { refineries: 0, ..healthy }));
        assert!(!income_investment_allowed(IncomeInvestmentFacts { harvesters: 0, ..healthy }));
        assert!(!income_investment_allowed(IncomeInvestmentFacts { under_attack: true, ..healthy }));
        assert!(!income_investment_allowed(IncomeInvestmentFacts { recovering_income: true, ..healthy }));
        assert!(!income_investment_allowed(IncomeInvestmentFacts { power_short: true, ..healthy }));
        assert!(!income_investment_allowed(IncomeInvestmentFacts { power_blackout: true, ..healthy }));
        assert!(!income_investment_allowed(IncomeInvestmentFacts { local_air_emergency: true, ..healthy }));
    }

    #[test]
    fn economic_and_technology_structures_are_harvester_reserve_exempt() {
        for traits in [
            StructureInvestmentTraits { ore_purifier: true, ..Default::default() },
            StructureInvestmentTraits { factory_plant: true, ..Default::default() },
            StructureInvestmentTraits { cloning: true, ..Default::default() },
            StructureInvestmentTraits { power_core: true, ..Default::default() },
            StructureInvestmentTraits { refinery_core: true, ..Default::default() },
            StructureInvestmentTraits { weapons_core: true, ..Default::default() },
            StructureInvestmentTraits { radar_core: true, ..Default::default() },
            StructureInvestmentTraits { tech_core: true, ..Default::default() },
        ] {
            assert!(earns_its_keep(traits));
        }
        assert!(!earns_its_keep(StructureInvestmentTraits::default()));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildRole {
    Power,
    Refinery,
    WeaponsFactory,
    Defense,
    Planned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderedBuildOption {
    pub type_id: i64,
    pub role: BuildRole,
    pub plan_step: Option<usize>,
    pub power_draw: i32,
    pub research_type: bool,
    pub superweapon: bool,
    pub support_superweapon: bool,
    pub breaks_power_reserve: bool,
    pub projected_power_deficit: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildOrderOptions {
    /// First available type in the native Power list, after producer/legal checks.
    pub power: Option<OrderedBuildOption>,
    pub first_refinery: Option<OrderedBuildOption>,
    pub recovery_weapons_factory: Option<OrderedBuildOption>,
    pub emergency_defense: Option<OrderedBuildOption>,
    /// `foreign_tech_building` precedes the ordinary build-plan answer.
    pub foreign_technology: Option<OrderedBuildOption>,
    pub regular_plan: Option<OrderedBuildOption>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildOrderFacts {
    pub power_short: bool,
    pub refineries: usize,
    pub harvesters: usize,
    pub owned_weapons_factories: usize,
    pub needs_power_reserve: bool,
    pub defense_item_admitted: bool,
    pub base_defended: bool,
    pub base_cell_known: bool,
    pub enemies_near_base: usize,
    pub owns_power: bool,
    pub power_blackout: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildOrderStage {
    BrownoutRecovery,
    FirstRefineryRecovery,
    FactoryRecovery,
    PowerMargin,
    EmergencyDefense,
    ForeignTechnology,
    RegularPlan,
    MissingPowerFallback,
    DefensePowerReplacement,
    ConsumerPowerPrerequisite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildOrderDecision {
    pub option: OrderedBuildOption,
    pub stage: BuildOrderStage,
}

fn build_decision(option: OrderedBuildOption, stage: BuildOrderStage) -> BuildOrderDecision {
    BuildOrderDecision { option, stage }
}

/// Applies the high-level order from Legacy `next_building_for` to candidates
/// already resolved against native rules. Candidate discovery, plan-step
/// evaluation, and all command execution remain with the host.
pub fn choose_build_order(
    facts: BuildOrderFacts,
    options: BuildOrderOptions,
) -> Option<BuildOrderDecision> {
    if facts.power_short {
        if let Some(option) = options.power {
            return Some(build_decision(option, BuildOrderStage::BrownoutRecovery));
        }
    }
    if facts.refineries == 0 {
        if let Some(option) = options.first_refinery {
            return Some(build_decision(option, BuildOrderStage::FirstRefineryRecovery));
        }
    }
    if facts.harvesters == 0 && facts.refineries > 0 && facts.owned_weapons_factories == 0 {
        if let Some(option) = options.recovery_weapons_factory {
            return Some(build_decision(option, BuildOrderStage::FactoryRecovery));
        }
    }
    if facts.needs_power_reserve {
        if let Some(option) = options.power {
            return Some(build_decision(option, BuildOrderStage::PowerMargin));
        }
    }

    let can_emergency_defend = facts.defense_item_admitted
        && facts.refineries > 0
        && facts.harvesters > 0
        && !facts.base_defended
        && facts.base_cell_known
        && facts.enemies_near_base > 0;
    if can_emergency_defend {
        if let Some(defense) = options.emergency_defense {
            if defense.breaks_power_reserve {
                if let Some(power) = options.power {
                    return Some(build_decision(power, BuildOrderStage::DefensePowerReplacement));
                }
            } else {
                return Some(build_decision(defense, BuildOrderStage::EmergencyDefense));
            }
        }
    }

    let chosen = options.foreign_technology
        .map(|option| (option, BuildOrderStage::ForeignTechnology))
        .or_else(|| options.regular_plan.map(|option| (option, BuildOrderStage::RegularPlan)));
    let Some((chosen, stage)) = chosen else {
        if !facts.owns_power {
            return options.power.map(|option|
                build_decision(option, BuildOrderStage::MissingPowerFallback));
        }
        return None;
    };

    if facts.power_blackout && chosen.power_draw < 0 { return None; }
    if chosen.role == BuildRole::Defense && chosen.breaks_power_reserve {
        return options.power.map(|option|
            build_decision(option, BuildOrderStage::DefensePowerReplacement));
    }
    if !chosen.research_type
        && !chosen.superweapon
        && !chosen.support_superweapon
        && chosen.projected_power_deficit
    {
        if let Some(power) = options.power {
            return Some(build_decision(power, BuildOrderStage::ConsumerPowerPrerequisite));
        }
    }
    Some(build_decision(chosen, stage))
}
