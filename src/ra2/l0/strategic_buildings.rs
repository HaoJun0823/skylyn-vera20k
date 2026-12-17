//! Strategic/superweapon building policy migrated from Legacy `assist/build.rs`.
//! Native SuperWeapon/RuleSet/Observation interpretation stays in the host.
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategicPowerKind {
    MultiMissile,
    LightningStorm,
    ChronoSphere,
    PsychicDominator,
    GeneticConverter,
    IronCurtain,
    ForceShield,
    ParaDrop,
    AmerParaDrop,
    SpyPlane,
    PsychicReveal,
    UnitDelivery,
    Other,
}

pub fn strategic_kind(kind: StrategicPowerKind) -> bool {
    matches!(kind, StrategicPowerKind::MultiMissile
        | StrategicPowerKind::LightningStorm | StrategicPowerKind::ChronoSphere
        | StrategicPowerKind::PsychicDominator | StrategicPowerKind::GeneticConverter
        | StrategicPowerKind::IronCurtain)
}

pub fn grants_strike(nuke_silo: bool, powers: &[StrategicPowerKind]) -> bool {
    nuke_silo || powers.iter().any(|kind| matches!(kind,
        StrategicPowerKind::MultiMissile | StrategicPowerKind::LightningStorm
        | StrategicPowerKind::ChronoSphere | StrategicPowerKind::PsychicDominator
        | StrategicPowerKind::GeneticConverter))
}

pub fn damages_base(nuke_silo: bool, powers: &[StrategicPowerKind]) -> bool {
    nuke_silo || powers.iter().any(|kind| matches!(kind,
        StrategicPowerKind::MultiMissile | StrategicPowerKind::LightningStorm
        | StrategicPowerKind::PsychicDominator))
}

pub fn grants_support(powers: &[StrategicPowerKind]) -> bool {
    powers.iter().any(|kind| matches!(kind,
        StrategicPowerKind::ParaDrop | StrategicPowerKind::AmerParaDrop
        | StrategicPowerKind::SpyPlane | StrategicPowerKind::PsychicReveal
        | StrategicPowerKind::UnitDelivery))
}

pub fn missing_powers(
    owned: &BTreeSet<i64>,
    provided: &BTreeSet<i64>,
) -> usize {
    provided.difference(owned).count()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrategicFacilityCandidate {
    pub type_id: i64,
    pub missing_power_count: usize,
    pub grants_strike: bool,
    pub damages_base: bool,
    pub available: bool,
    pub already_owned: bool,
    pub in_production: bool,
    pub producer_available: bool,
    pub cost: i32,
}

impl StrategicFacilityCandidate {
    pub fn admissible(self) -> bool {
        self.available && !self.already_owned && !self.in_production
            && self.producer_available && self.cost > 0
            && self.missing_power_count > 0
    }
}

/// Legacy first-strike pass requires a facility that grants an offensive
/// strike. The additional pass can acquire any still-missing strategic power.
/// Damaging-base facilities rank first, then the largest missing-power set,
/// then stable native type ID.
pub fn choose_strategic_facility(
    candidates: &[StrategicFacilityCandidate],
    first_strike_only: bool,
) -> Option<i64> {
    candidates.iter().copied()
        .filter(|c| c.admissible() && (!first_strike_only || c.grants_strike))
        .max_by_key(|c| (
            c.damages_base,
            c.missing_power_count,
            std::cmp::Reverse(c.type_id),
        ))
        .map(|c| c.type_id)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReplacementCapacity {
    pub ground_factory: bool,
    pub infantry_factory: bool,
    pub legal_ground_combat: bool,
    pub legal_infantry_combat: bool,
    pub ground_factory_tech_excluded: bool,
    pub infantry_factory_tech_excluded: bool,
}

/// Mirrors Legacy `can_replace_units`: both production domains are ideal;
/// one missing domain is tolerated only when its tech is excluded and the
/// remaining domain can actually produce combat units.
pub fn can_replace_units(c: ReplacementCapacity) -> bool {
    if c.ground_factory && c.infantry_factory { return true; }
    (c.infantry_factory && !c.ground_factory
        && c.ground_factory_tech_excluded && c.legal_infantry_combat)
        || (c.ground_factory && !c.infantry_factory
            && c.infantry_factory_tech_excluded && c.legal_ground_combat)
}

pub fn two_strip_budget_admits(free: i32, committed: i32, price: i32) -> bool {
    free.saturating_sub(committed.max(0)) >= price.max(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisionAdmissionFacts {
    pub director_permits: bool,
    pub already_owned: bool,
    pub research_bank_active: bool,
    pub type_in_production: bool,
    pub native_available: bool,
    pub cost: i32,
    pub free: i32,
    pub quality_reserve: i32,
    pub power_short: bool,
    pub site_retry_active: bool,
}

/// The satellite is an immediate surplus buy: it never opens a new savings
/// bank and keeps the native uniqueness, producer, power, and site checks.
pub fn spy_satellite_admissible(f: VisionAdmissionFacts) -> bool {
    f.director_permits
        && !f.already_owned
        && !f.research_bank_active
        && !f.type_in_production
        && f.native_available
        && f.cost > 0
        && f.free.saturating_sub(f.quality_reserve)
            >= f.cost.saturating_add(700)
        && !f.power_short
        && !f.site_retry_active
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrategicFundsFacts {
    pub free: i32,
    pub quality_reserve: i32,
    pub harvester_reserve: i32,
    pub income_rate: Option<i32>,
    /// Facility plus the selected prerequisite generator, when needed.
    pub total_price: i32,
}

/// A strategic purchase may use at most one measured income interval after
/// quality and miner reserves. Unknown or non-positive income cannot finance
/// the shortfall.
pub fn strategic_funds_admit(f: StrategicFundsFacts) -> bool {
    if f.total_price <= 0 { return false; }
    let free = f.free
        .saturating_sub(f.quality_reserve)
        .saturating_sub(f.harvester_reserve);
    free >= f.total_price || f.income_rate.is_some_and(|rate| {
        rate > 0 && i64::from(f.total_price) - i64::from(free) <= i64::from(rate)
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MilestoneContext {
    pub field_operation: bool,
    pub under_attack: bool,
    pub recovering_income: bool,
    pub recovering_under_fire: bool,
    pub mobilizing: bool,
    pub power_blackout: bool,
    pub yards: usize,
    pub refineries: usize,
    pub harvesters: usize,
    pub available_ground_fighters: usize,
    pub healthy_ground_hulls: usize,
    pub power_short: bool,
    pub building_queue_busy: bool,
    pub building_request_pending: bool,
    pub local_air_emergency: bool,
    pub free: i32,
    pub vehicle_line_floor: i32,
}

impl MilestoneContext {
    pub fn admitted(self) -> bool {
        !self.field_operation
            && !self.under_attack
            && !self.recovering_income
            && !self.recovering_under_fire
            && !self.mobilizing
            && !self.power_blackout
            && self.yards > 0
            && self.refineries > 0
            && self.harvesters >= 2
            && self.available_ground_fighters >= 6
            && self.healthy_ground_hulls >= 2
            && !self.power_short
            && !self.building_queue_busy
            && !self.building_request_pending
            && !self.local_air_emergency
    }

    fn investable_free(self) -> i32 {
        self.free.saturating_sub(self.vehicle_line_floor.max(0).saturating_mul(2))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MilestoneKind {
    Purifier,
    OffensiveStrike,
    SupportWeapon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MilestoneCandidate {
    pub kind: MilestoneKind,
    pub type_id: i64,
    /// Retains `ore_purifier_building`'s native list order for purifier ties.
    pub rule_order: usize,
    pub missing_power_count: usize,
    pub cost: i32,
    pub generator_cost: Option<i32>,
    pub power_gap: i32,
    pub generator_type_id: Option<i64>,
    pub native_legal: bool,
    pub producer_available: bool,
    pub not_in_production: bool,
    pub outside_queue_cooldown: bool,
    pub outside_site_retry: bool,
    pub automatic_tech_allowed: bool,
    pub research_admissible: bool,
    pub director_permits: bool,
    pub purifier_profitable: bool,
    pub funding_free: i32,
    pub quality_reserve: i32,
    pub harvester_reserve: i32,
    pub income_rate: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MilestoneChoice {
    pub kind: MilestoneKind,
    pub objective_type_id: i64,
    /// If power is short, start this generator before the objective.
    pub first_type_id: i64,
}

fn milestone_candidate_funded(candidate: MilestoneCandidate, free: i32) -> bool {
    if candidate.cost <= 0 { return false; }
    let Some(generator_cost) = candidate.generator_cost else { return false; };
    if generator_cost < 0 { return false; }
    let total = candidate.cost.saturating_add(generator_cost);
    let generator_exists = candidate.power_gap <= 0 || candidate.generator_type_id.is_some();
    candidate.native_legal
        && candidate.producer_available
        && candidate.not_in_production
        && candidate.outside_queue_cooldown
        && candidate.outside_site_retry
        && generator_exists
        && free >= total
}

/// A paid first purifier takes precedence; otherwise start the most useful
/// funded base-damaging facility. The host applies the resulting request and
/// only commits bank/reserve side effects after observing its real outbox.
pub fn choose_funded_milestone(
    context: MilestoneContext,
    candidates: &[MilestoneCandidate],
) -> Option<MilestoneChoice> {
    if !context.admitted() { return None; }
    let free = context.investable_free();
    let purifier = candidates.iter().copied()
        .filter(|candidate| candidate.kind == MilestoneKind::Purifier
            && candidate.automatic_tech_allowed
            && candidate.director_permits
            && candidate.purifier_profitable
            && milestone_candidate_funded(*candidate, free))
        .min_by_key(|candidate| candidate.rule_order);
    let selected = purifier.or_else(|| {
        candidates.iter().copied()
            .filter(|candidate| candidate.kind == MilestoneKind::OffensiveStrike
                && candidate.missing_power_count > 0
                && candidate.research_admissible
                && candidate.director_permits
                && milestone_candidate_funded(*candidate, free))
            .min_by_key(|candidate| (
                std::cmp::Reverse(candidate.missing_power_count),
                candidate.cost,
                candidate.type_id,
            ))
    })?;
    Some(MilestoneChoice {
        kind: selected.kind,
        objective_type_id: selected.type_id,
        first_type_id: if selected.power_gap > 0 {
            selected.generator_type_id?
        } else {
            selected.type_id
        },
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProactiveStrikeContext {
    pub superweapons_enabled: bool,
    pub under_attack: bool,
    pub recovering_income: bool,
    pub recovering_under_fire: bool,
    pub mobilizing: bool,
    pub power_blackout: bool,
    pub yards: usize,
    pub refineries: usize,
    pub harvesters: usize,
    pub held_type_id: Option<i64>,
}

/// Chooses a legally fundable strike/support facility. A current bank target
/// wins first, followed by damaging facilities, missing-power coverage,
/// lower price, and stable type ID.
pub fn choose_proactive_strike(
    context: ProactiveStrikeContext,
    candidates: &[MilestoneCandidate],
) -> Option<MilestoneChoice> {
    if !context.superweapons_enabled
        || context.under_attack
        || context.recovering_income
        || context.recovering_under_fire
        || context.mobilizing
        || context.power_blackout
        || context.yards == 0
        || context.refineries == 0
        || context.harvesters == 0
    { return None; }
    let candidate = candidates.iter().copied()
        .filter(|candidate| candidate.missing_power_count > 0
            && candidate.research_admissible
            && candidate.director_permits
            && candidate.generator_cost.is_some_and(|generator_cost|
                generator_cost >= 0 &&
                strategic_funds_admit(StrategicFundsFacts {
                    free: candidate.funding_free,
                    quality_reserve: candidate.quality_reserve,
                    harvester_reserve: candidate.harvester_reserve,
                    income_rate: candidate.income_rate,
                    total_price: candidate.cost.saturating_add(generator_cost),
                })))
        .min_by_key(|candidate| (
            context.held_type_id != Some(candidate.type_id),
            candidate.kind != MilestoneKind::OffensiveStrike,
            std::cmp::Reverse(candidate.missing_power_count),
            candidate.cost,
            candidate.type_id,
        ))?;
    Some(MilestoneChoice {
        kind: candidate.kind,
        objective_type_id: candidate.type_id,
        first_type_id: candidate.type_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strategic_power_classification_matches_offensive_and_defensive_sets() {
        for kind in [StrategicPowerKind::MultiMissile, StrategicPowerKind::LightningStorm,
            StrategicPowerKind::ChronoSphere, StrategicPowerKind::PsychicDominator,
            StrategicPowerKind::GeneticConverter, StrategicPowerKind::IronCurtain] {
            assert!(strategic_kind(kind));
        }
        assert!(!strategic_kind(StrategicPowerKind::ForceShield));
        assert!(grants_strike(false, &[StrategicPowerKind::ForceShield,
            StrategicPowerKind::ChronoSphere]));
        assert!(!grants_strike(false, &[StrategicPowerKind::ForceShield]));
        assert!(grants_strike(true, &[]));
    }

    #[test]
    fn damaging_base_subset_excludes_chrono_and_genetic_effects() {
        assert!(damages_base(false, &[StrategicPowerKind::PsychicDominator]));
        assert!(damages_base(true, &[]));
        assert!(!damages_base(false, &[StrategicPowerKind::ChronoSphere]));
        assert!(!damages_base(false, &[StrategicPowerKind::GeneticConverter]));
    }

    #[test]
    fn support_powers_are_not_misclassified_as_strike_facilities() {
        for kind in [StrategicPowerKind::ParaDrop, StrategicPowerKind::AmerParaDrop,
            StrategicPowerKind::SpyPlane, StrategicPowerKind::PsychicReveal,
            StrategicPowerKind::UnitDelivery] {
            assert!(grants_support(&[kind]));
            assert!(!grants_strike(false, &[kind]));
        }
        assert!(!grants_support(&[StrategicPowerKind::IronCurtain]));
    }

    #[test]
    fn missing_power_count_is_set_difference_not_raw_provider_count() {
        let owned = [1, 2, 4].into_iter().collect();
        let provided = [2, 3, 4, 5].into_iter().collect();
        assert_eq!(missing_powers(&owned, &provided), 2);
    }

    fn candidate(id: i64, missing: usize, strike: bool, damage: bool) -> StrategicFacilityCandidate {
        StrategicFacilityCandidate { type_id: id, missing_power_count: missing,
            grants_strike: strike, damages_base: damage, available: true,
            already_owned: false, in_production: false, producer_available: true, cost: 5000 }
    }

    #[test]
    fn strategic_facility_first_strike_and_additional_pass_have_distinct_filters() {
        let candidates = [
            candidate(1, 3, false, true),
            candidate(2, 1, true, true),
            candidate(3, 2, true, false),
        ];
        assert_eq!(choose_strategic_facility(&candidates, true), Some(2));
        assert_eq!(choose_strategic_facility(&candidates, false), Some(1));
    }

    #[test]
    fn strategic_facility_rejects_owned_queued_unproducible_or_unavailable_types() {
        let mut a = candidate(1, 2, true, true); a.already_owned = true;
        let mut b = candidate(2, 2, true, true); b.in_production = true;
        let mut c = candidate(3, 2, true, true); c.producer_available = false;
        let mut d = candidate(4, 2, true, true); d.available = false;
        assert_eq!(choose_strategic_facility(&[a,b,c,d], false), None);
    }

    #[test]
    fn replacement_capacity_requires_real_alternative_or_both_factories() {
        assert!(can_replace_units(ReplacementCapacity {
            ground_factory: true, infantry_factory: true, ..Default::default()
        }));
        assert!(can_replace_units(ReplacementCapacity {
            ground_factory: false, infantry_factory: true,
            ground_factory_tech_excluded: true, legal_infantry_combat: true,
            ..Default::default()
        }));
        assert!(can_replace_units(ReplacementCapacity {
            ground_factory: true, infantry_factory: false,
            infantry_factory_tech_excluded: true, legal_ground_combat: true,
            ..Default::default()
        }));
        assert!(!can_replace_units(ReplacementCapacity {
            ground_factory: true, infantry_factory: false,
            infantry_factory_tech_excluded: false, legal_ground_combat: true,
            ..Default::default()
        }));
    }

    #[test]
    fn dual_strip_budget_subtracts_nonnegative_committed_cost_safely() {
        assert!(two_strip_budget_admits(4000, 2000, 1500));
        assert!(!two_strip_budget_admits(3000, 2000, 1500));
        assert!(!two_strip_budget_admits(1000, 0, 1200));
        assert!(two_strip_budget_admits(3000, 2000, 1000));
        assert!(two_strip_budget_admits(i32::MAX, -1, i32::MAX));
    }
}
