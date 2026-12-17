//! Pure technology and optional-research policy migrated from Legacy
//! `sim/strategy/assist/build.rs`. The host resolves rules, ownership,
//! production, power and native CanBuild facts.

use std::collections::BTreeMap;

pub const RESEARCH_WAIT_LIMIT: u64 = 900;
pub const RESEARCH_RETRY_LIMIT: u64 = 900;

pub fn declared_tech_allowed(level: Option<i32>, required: i32) -> bool {
    required >= 0 && level.is_some_and(|limit| required <= limit)
}

/// Automatic selection allows an unknown/negative house ceiling to reach the
/// native admission check; it still rejects negative per-type requirements.
pub fn automatic_tech_allowed(level: Option<i32>, required: i32) -> bool {
    level
        .filter(|limit| *limit >= 0)
        .is_none_or(|limit| required >= 0 && required <= limit)
}

/// This is positive evidence of an explicit cap, not evidence that a
/// prerequisite is merely missing.
pub fn explicit_tech_exclusion(level: Option<i32>, required: i32) -> bool {
    required == -1 || level.is_some_and(|limit| limit >= 0 && required > limit)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResearchBuildingTraits {
    pub is_building: bool,
    pub positive_power_output: bool,
    pub resource_destination: bool,
    pub build_const_eligible: bool,
    pub wall: bool,
    pub base_defense: bool,
    pub infantry_factory: bool,
    pub vehicle_factory: bool,
    pub named_tech_or_radar: bool,
    pub radar_or_tech_group_prerequisite: bool,
    pub aircraft_factory: bool,
    pub strategic_facility: bool,
    pub spy_satellite: bool,
    pub powers_unit: bool,
}

/// Rule-derived type classification used by the old research wait and power
/// splice. Fixed names are not inferred here; the host projects rule arrays.
pub fn is_research_type(t: ResearchBuildingTraits) -> bool {
    if !t.is_building
        || t.positive_power_output
        || t.resource_destination
        || t.build_const_eligible
        || t.wall
        || t.base_defense
        || t.infantry_factory
        || t.vehicle_factory
    {
        return false;
    }
    t.named_tech_or_radar
        || t.radar_or_tech_group_prerequisite
        || t.aircraft_factory
        || t.strategic_facility
        || t.spy_satellite
        || t.powers_unit
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeCanBuild {
    Yes,
    No,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingRoleProduct {
    /// Unknown products block a proof of permanent technology exclusion.
    pub type_known: bool,
    pub matches_role: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleProvider {
    pub type_known: bool,
    pub matches_role: Option<bool>,
    pub house_owned: bool,
    pub required_level: i32,
    pub native_can_build: NativeCanBuild,
    pub in_production: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoleTechExclusionFacts {
    pub pending_production_commands: bool,
    pub tech_level: Option<i32>,
    pub pending_products: Vec<PendingRoleProduct>,
    /// Every type in the native category array is represented. A missing type
    /// or unknown role match prevents the exclusion proof.
    pub providers: Vec<RoleProvider>,
}

/// A role is excluded only when there is at least one owned provider, all owned
/// providers are explicitly capped, and every possible provider is known to
/// be natively unavailable and not already being produced.
pub fn role_tech_excluded(f: &RoleTechExclusionFacts) -> bool {
    if f.pending_production_commands
        || f.pending_products.iter().any(|product| {
            !product.type_known || product.matches_role != Some(false)
        })
    {
        return false;
    }

    let mut own_provider = false;
    for provider in &f.providers {
        if !provider.type_known {
            return false;
        }
        match provider.matches_role {
            Some(false) => continue,
            None => return false,
            Some(true) => {}
        }
        if provider.house_owned {
            own_provider = true;
            if !explicit_tech_exclusion(f.tech_level, provider.required_level) {
                return false;
            }
        }
    }
    if !own_provider {
        return false;
    }
    f.providers.iter().filter(|provider| provider.matches_role == Some(true)).all(|provider| {
        provider.native_can_build == NativeCanBuild::No
            && provider.in_production == Some(false)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreferredProvider {
    pub is_resource_destination: bool,
    pub house_owned: bool,
    pub required_level: i32,
}

/// Special first-bay exemption in the original recovery policy.
pub fn refinery_tech_excluded(
    production_enabled: bool,
    yards: usize,
    refineries: usize,
    tech_level: Option<i32>,
    preferred: &[PreferredProvider],
    all_role_providers_excluded: bool,
) -> bool {
    if !production_enabled || yards == 0 || refineries > 0 {
        return false;
    }
    if preferred.iter().any(|provider| {
        provider.is_resource_destination
            && provider.house_owned
            && !explicit_tech_exclusion(tech_level, provider.required_level)
    }) {
        return false;
    }
    all_role_providers_excluded
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlternativeWorkerSource {
    pub is_resource_destination: bool,
    pub supplies_free_or_slave_worker: bool,
    pub owned_count: usize,
    pub house_owned: bool,
    pub explicitly_tech_excluded: bool,
    pub native_can_build: NativeCanBuild,
}

pub fn worker_tech_excluded(
    harvesters: usize,
    sources: &[AlternativeWorkerSource],
    worker_role_excluded: bool,
) -> bool {
    if harvesters > 0 {
        return false;
    }
    if sources.iter().any(|source| {
        source.is_resource_destination
            && source.supplies_free_or_slave_worker
            && (source.owned_count > 0
                || source.house_owned && !source.explicitly_tech_excluded
                || source.native_can_build != NativeCanBuild::No)
    }) {
        return false;
    }
    worker_role_excluded
}

/// A non-mining economy is recognized only from positive measured income and
/// a real recurring cash source, when the ordinary ore chain is absent.
pub fn alternate_income(
    refineries: usize,
    harvesters: usize,
    income_rate: Option<i32>,
    recurring_cash_asset: bool,
    refinery_role_excluded: bool,
    worker_role_excluded: bool,
) -> bool {
    if refineries > 0 && harvesters > 0
        || !income_rate.is_some_and(|rate| rate > 0)
        || !recurring_cash_asset
    {
        return false;
    }
    if refineries == 0 && refinery_role_excluded {
        return true;
    }
    worker_role_excluded
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeneratorCandidate {
    pub type_id: i64,
    pub output: i32,
    pub cost: i32,
    /// The native adapter combines producer, ownership, prerequisite and
    /// existing-production checks in this fact.
    pub available: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeneratorChoice {
    pub type_id: i64,
    pub cost: i32,
}

/// Rule-list order is retained: the first legal generator that covers the
/// projected deficit is the prerequisite investment.
pub fn research_generator(
    power_gap: i32,
    candidates: &[GeneratorCandidate],
) -> Option<GeneratorChoice> {
    if power_gap <= 0 {
        return None;
    }
    candidates
        .iter()
        .find(|candidate| candidate.available && candidate.output >= power_gap && candidate.cost > 0)
        .map(|candidate| GeneratorChoice {
            type_id: candidate.type_id,
            cost: candidate.cost,
        })
}

/// Unlike `research_generator`, no deficit is represented by a known zero
/// price so ordinary research does not need a generator candidate.
pub fn research_power_price(
    power_gap: i32,
    candidates: &[GeneratorCandidate],
) -> Option<i32> {
    if power_gap <= 0 {
        Some(0)
    } else {
        research_generator(power_gap, candidates).map(|choice| choice.cost)
    }
}

pub fn optional_tech_admissible(
    free: i32,
    income_rate: Option<i32>,
    price: i32,
    legal: bool,
    site_retry_after: Option<u64>,
    now: u64,
) -> bool {
    legal
        && site_retry_after.is_none_or(|at| now >= at)
        && (free >= price
            || income_rate.is_some_and(|rate| {
                rate > 0 && i64::from(price) - i64::from(free) <= i64::from(rate)
            }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependentUnitFacts {
    NotApplicable,
    Unknown,
    Known {
        required_level: i32,
        native_can_build: NativeCanBuild,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResearchAdmissionFacts {
    pub is_research_type: bool,
    pub is_capital_investment: bool,
    pub native_available: bool,
    pub power_blackout: bool,
    pub tech_level: Option<i32>,
    pub required_level: i32,
    pub dependent_unit: DependentUnitFacts,
    pub price: i32,
    /// `None` means the host could not find an adequate legal generator.
    pub generator_price: Option<i32>,
    pub site_retry_after: Option<u64>,
    pub now: u64,
}

/// Full pure admission for optional research. A missing generator, failed
/// native candidate gate, cap, blackout, dependent-unit limit, site backoff or
/// one-income-period funding limit rejects the purchase.
pub fn research_admissible(
    free: i32,
    income_rate: Option<i32>,
    f: ResearchAdmissionFacts,
) -> bool {
    if !f.native_available {
        return false;
    }
    if !f.is_research_type {
        return !f.is_capital_investment
            || automatic_tech_allowed(f.tech_level, f.required_level);
    }
    if f.power_blackout || !automatic_tech_allowed(f.tech_level, f.required_level) {
        return false;
    }
    match f.dependent_unit {
        DependentUnitFacts::NotApplicable => {}
        DependentUnitFacts::Unknown => return false,
        DependentUnitFacts::Known {
            required_level,
            native_can_build,
        } => {
            if !automatic_tech_allowed(f.tech_level, required_level)
                || native_can_build != NativeCanBuild::Yes
                    && !declared_tech_allowed(f.tech_level, required_level)
            {
                return false;
            }
        }
    }
    let Some(generator_price) = f.generator_price else {
        return false;
    };
    optional_tech_admissible(
        free,
        income_rate,
        f.price.saturating_add(generator_price),
        f.price > 0,
        f.site_retry_after,
        f.now,
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TechFrontierCounts {
    pub legal: usize,
    pub declared_capped: usize,
    pub other_unavailable: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TechFrontierCandidate {
    pub automatic_limit_allows: bool,
    pub native_can_build: NativeCanBuild,
    pub producer_available: bool,
}

/// Pure counters used by the old periodic tech-frontier report. Logging and
/// cadence stay in the host, while the classification is shared policy.
pub fn tech_frontier_counts(candidates: &[TechFrontierCandidate]) -> TechFrontierCounts {
    let mut counts = TechFrontierCounts::default();
    for candidate in candidates {
        if !candidate.automatic_limit_allows {
            counts.declared_capped += 1;
        } else if candidate.native_can_build == NativeCanBuild::Yes && candidate.producer_available {
            counts.legal += 1;
        } else {
            counts.other_unavailable += 1;
        }
    }
    counts
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResearchItem {
    Tech,
    Radar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProactiveTechCandidate {
    pub type_id: i64,
    pub item: ResearchItem,
    pub in_build_type_list: bool,
    pub available_core_fallback: bool,
    pub price: i32,
    pub admissible: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProactiveTechContext {
    pub mobilizing: bool,
    pub under_attack: bool,
    pub recovering_income: bool,
    pub recovering_under_fire: bool,
    pub yards: usize,
    pub refineries: usize,
    pub harvesters: usize,
    pub available_fighters: usize,
    pub healthy_ground_hulls: usize,
    pub owned_tech: usize,
    pub owned_radar: usize,
    pub may_build_tech: bool,
    pub may_build_radar: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProactiveTechChoice {
    pub item: ResearchItem,
    pub type_id: i64,
}

fn choose_research_item(
    item: ResearchItem,
    candidates: &[ProactiveTechCandidate],
) -> Option<i64> {
    candidates
        .iter()
        .filter(|candidate| candidate.item == item && candidate.in_build_type_list && candidate.admissible)
        .min_by_key(|candidate| (candidate.price, candidate.type_id))
        .map(|candidate| candidate.type_id)
        .or_else(|| {
            candidates
                .iter()
                .find(|candidate| {
                    candidate.item == item
                        && candidate.available_core_fallback
                        && candidate.admissible
                })
                .map(|candidate| candidate.type_id)
        })
}

/// Legacy proactive research starts with a lab, and only tries radar when no
/// admissible lab exists. The military, economy, ownership and director gates
/// are kept in their original order.
pub fn proactive_tech_choice(
    context: ProactiveTechContext,
    candidates: &[ProactiveTechCandidate],
) -> Option<ProactiveTechChoice> {
    if context.mobilizing
        || context.under_attack
        || context.recovering_income
        || context.recovering_under_fire
        || context.yards == 0
        || context.refineries == 0
        || context.harvesters == 0
        || context.available_fighters < 6
        || context.healthy_ground_hulls < 4
        || context.owned_tech > 0
    {
        return None;
    }
    if let Some(type_id) = choose_research_item(ResearchItem::Tech, candidates) {
        return context
            .may_build_tech
            .then_some(ProactiveTechChoice { item: ResearchItem::Tech, type_id });
    }
    if context.owned_radar > 0 {
        return None;
    }
    choose_research_item(ResearchItem::Radar, candidates).and_then(|type_id| {
        context
            .may_build_radar
            .then_some(ProactiveTechChoice { item: ResearchItem::Radar, type_id })
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResearchWait {
    pub waiting: Option<(i64, u64)>,
    pub retry_after: BTreeMap<i64, u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResearchWaitFacts {
    pub now: u64,
    pub active_target: Option<i64>,
    pub native_available: bool,
    pub paid_or_ready: bool,
    pub site_blocked: bool,
    pub is_research_type: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResearchWaitUpdate {
    None,
    Retained { target: i64, until: u64 },
    Released {
        target: i64,
        interrupt_active_bank: bool,
        retry_after: Option<u64>,
    },
}

impl ResearchWait {
    /// Start a fixed appointment only when the target changes. Repeated calls
    /// for the same target do not renew its timeout.
    pub fn note(&mut self, target: i64, now: u64) {
        if self.waiting.is_none_or(|(old, _)| old != target) {
            self.waiting = Some((target, now.saturating_add(RESEARCH_WAIT_LIMIT)));
        }
    }

    pub fn retry_blocked(&self, target: i64, now: u64) -> bool {
        self.retry_after.get(&target).is_some_and(|until| now < *until)
    }

    /// Refresh or release a research appointment from current native facts.
    /// A short emergency interruption keeps the original deadline.
    pub fn refresh(&mut self, f: ResearchWaitFacts) -> ResearchWaitUpdate {
        self.retry_after.retain(|_, until| f.now < *until);
        let active = f.active_target;
        let pending = match (active, self.waiting) {
            (Some(id), Some((old, until))) if id == old => Some((id, until)),
            (Some(id), _) => Some((id, f.now.saturating_add(RESEARCH_WAIT_LIMIT))),
            (None, waiting) => waiting,
        };
        let Some((target, until)) = pending else {
            return ResearchWaitUpdate::None;
        };
        let expired = f.now >= until;
        if !f.native_available || f.paid_or_ready || f.site_blocked || expired {
            let retry_after = if expired && !f.paid_or_ready && f.is_research_type {
                let until = f.now.saturating_add(RESEARCH_RETRY_LIMIT);
                self.retry_after.insert(target, until);
                Some(until)
            } else {
                None
            };
            self.waiting = None;
            ResearchWaitUpdate::Released {
                target,
                interrupt_active_bank: active == Some(target),
                retry_after,
            }
        } else {
            self.waiting = Some((target, until));
            ResearchWaitUpdate::Retained { target, until }
        }
    }
}
