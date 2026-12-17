//! Native-aware building candidate filters migrated from Legacy
//! `assist/build.rs`. Rule arrays, live ownership, production and admission
//! are projected by the host in their native order.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreGroup {
    Power,
    Proc,
    Barracks,
    Factory,
    Radar,
    Tech,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactoryKind {
    None,
    Infantry,
    Vehicle,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreTypeFacts {
    pub is_building: bool,
    pub positive_power: bool,
    pub resource_destination: bool,
    pub factory: FactoryKind,
    pub naval: bool,
    pub configured_shipyard: bool,
}

pub fn core_role(f: CoreTypeFacts, group: CoreGroup) -> bool {
    f.is_building && match group {
        CoreGroup::Power => f.positive_power,
        CoreGroup::Proc => f.resource_destination,
        CoreGroup::Barracks => f.factory == FactoryKind::Infantry,
        CoreGroup::Factory => f.factory == FactoryKind::Vehicle
            && !f.naval && !f.configured_shipyard,
        CoreGroup::Radar | CoreGroup::Tech => true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreCandidateFacts {
    pub type_id: i64,
    pub role: CoreTypeFacts,
    pub is_preferred_type: bool,
    pub is_group_prerequisite: bool,
    pub native_can_build: bool,
    pub producer_available: bool,
    pub available: bool,
    pub owned_count: usize,
}

/// Candidates are passed in `BuildPower=` preference order followed by the
/// resolved prerequisite group's BuildingTypes order.
pub fn available_core(candidates: &[CoreCandidateFacts], group: CoreGroup) -> Option<i64> {
    candidates.iter().find(|candidate| {
        (candidate.is_preferred_type || candidate.is_group_prerequisite)
            && core_role(candidate.role, group)
            && candidate.native_can_build
            && candidate.producer_available
            && candidate.available
    }).map(|candidate| candidate.type_id)
}

/// Counts each native type once even when it appears in both the AI array and
/// the prerequisite group's alternatives.
pub fn owned_core(candidates: &[CoreCandidateFacts], group: CoreGroup) -> usize {
    let mut ids = BTreeMap::new();
    for candidate in candidates.iter().filter(|candidate| {
        (candidate.is_preferred_type || candidate.is_group_prerequisite)
            && core_role(candidate.role, group)
    }) {
        ids.entry(candidate.type_id).or_insert(candidate.owned_count);
    }
    ids.values().copied().sum()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructureAvailabilityFacts {
    pub is_building: bool,
    pub native_can_build: bool,
    pub producer_available: bool,
    pub in_production: bool,
    pub queue_cooldown: bool,
    pub draws_power: bool,
    pub power_blackout: bool,
    pub site_retry_after: Option<u64>,
    pub research_retry_after: Option<u64>,
    pub now: u64,
    pub positive_power_output: bool,
    pub grid_settling: bool,
}

/// Complete native gate used when scanning structural candidates. A blocked
/// early list member cannot hide a later type that is ready to start.
pub fn available_structure(f: StructureAvailabilityFacts) -> bool {
    f.is_building
        && f.native_can_build
        && f.producer_available
        && !f.in_production
        && !f.queue_cooldown
        && (!f.draws_power || !f.power_blackout)
        && f.site_retry_after.is_none_or(|at| f.now >= at)
        && f.research_retry_after.is_none_or(|at| f.now >= at)
        && !(f.positive_power_output && f.grid_settling)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeBuildability {
    No,
    Maybe,
    Yes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListedBuildCandidate {
    pub type_id: i64,
    pub native_can_build: NativeBuildability,
    pub house_owns: bool,
}

/// Legacy's first native-listed type accepts Maybe or Yes and checks house
/// ownership separately from `CanBuild`.
pub fn first_buildable(candidates: &[ListedBuildCandidate]) -> Option<i64> {
    candidates.iter().find(|candidate| {
        candidate.native_can_build != NativeBuildability::No && candidate.house_owns
    }).map(|candidate| candidate.type_id)
}

/// Keep a legal preferred candidate. Otherwise choose the first later legal
/// candidate; if none is legal, retain the original preference for recovery
/// and diagnostics instead of erasing intent.
pub fn prefer_native_candidate<T: Copy>(candidates: &[T], legal: impl Fn(T) -> bool) -> Option<T> {
    let (&preferred, rest) = candidates.split_first()?;
    if legal(preferred) { return Some(preferred); }
    rest.iter().copied().find(|candidate| legal(*candidate)).or(Some(preferred))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HouseOwnershipFacts<'a> {
    pub owner_list_empty: bool,
    pub country_known: bool,
    pub type_owner_mask: u32,
    pub country_owner_mask: u32,
    /// Masks derived from owned ConstructionYards and factories whose direct
    /// yard prerequisite identifies the production side.
    pub owned_producer_tech_masks: &'a [u32],
}

pub fn house_owns(f: HouseOwnershipFacts<'_>) -> bool {
    f.owner_list_empty
        || !f.country_known
        || f.type_owner_mask == 0
        || f.type_owner_mask & f.country_owner_mask != 0
        || f.owned_producer_tech_masks.iter().any(|mask| mask & f.type_owner_mask != 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProducerTechFacts<'a> {
    pub is_construction_yard: bool,
    pub is_factory: bool,
    pub owner_mask: u32,
    /// Direct prerequisite BuildingTypes proven by the host to be yards.
    pub prerequisite_yard_masks: &'a [u32],
}

/// A Construction Yard owns its country family. A factory obtains it only
/// from its direct yard prerequisites; other producers grant no roster.
pub fn producer_tech_mask(f: ProducerTechFacts<'_>) -> u32 {
    if f.is_construction_yard { return f.owner_mask; }
    if !f.is_factory { return 0; }
    f.prerequisite_yard_masks.iter().fold(0, |mask, side| mask | side)
}

pub fn foreign_yard(is_construction_yard: bool, country_known: bool,
    yard_owner_mask: u32, country_owner_mask: u32) -> bool {
    is_construction_yard && country_known && yard_owner_mask != 0
        && yard_owner_mask & country_owner_mask == 0
}

/// Direct prerequisite-yard links determine foreign tech; unknown or
/// non-yard prerequisites do not create a foreign tree.
pub fn foreign_tech_for_yard(
    country_known: bool,
    country_owner_mask: u32,
    direct_prerequisite_yards: &[(bool, u32)],
) -> bool {
    country_known && direct_prerequisite_yards.iter().any(|(is_yard, mask)| {
        *is_yard && *mask != 0 && *mask & country_owner_mask == 0
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForeignUnitFacts {
    pub country_known: bool,
    pub country_owner_mask: u32,
    pub unit_owner_mask: u32,
    pub current_producer_tech_mask: u32,
    pub has_foreign_yard_or_tech_prerequisite: bool,
    pub house_owns: bool,
    pub native_can_build: bool,
    pub producer_available: bool,
}

pub fn foreign_unit(f: ForeignUnitFacts) -> bool {
    if !f.country_known { return false; }
    let foreign = f.unit_owner_mask != 0
        && f.unit_owner_mask & f.country_owner_mask == 0;
    let producer_only_foreign = f.unit_owner_mask == 0
        && f.current_producer_tech_mask != 0
        && f.current_producer_tech_mask & f.country_owner_mask == 0;
    (foreign || f.has_foreign_yard_or_tech_prerequisite || producer_only_foreign)
        && f.house_owns && f.native_can_build && f.producer_available
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForeignTechItem {
    Power,
    Barracks,
    Refinery,
    Weapons,
    Radar,
    Tech,
}

impl ForeignTechItem {
    fn priority(self) -> usize {
        match self {
            Self::Power => 0,
            Self::Barracks => 1,
            Self::Refinery => 2,
            Self::Weapons => 3,
            Self::Radar => 4,
            Self::Tech => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForeignTechCandidate {
    pub yard_order: usize,
    pub type_order: usize,
    pub item: ForeignTechItem,
    pub type_id: i64,
    pub directly_requires_yard: bool,
    pub item_admitted: bool,
    pub already_owned_or_ready: bool,
    pub available: bool,
    pub native_can_build: bool,
    pub producer_available: bool,
    pub in_production: bool,
    pub cost: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForeignTechContext {
    pub has_owned_native_yard: bool,
    pub refineries: usize,
    pub harvesters: usize,
    pub free: i32,
    pub income_rate: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForeignTechChoice {
    pub item: ForeignTechItem,
    pub type_id: i64,
}

/// Walk foreign yards first, then the Legacy item order (power, barracks,
/// refinery, weapons, radar, tech), then each configured type list. Only a
/// direct prerequisite-yard match can advance that yard's own tree.
pub fn choose_foreign_tech_building(
    context: ForeignTechContext,
    candidates: &[ForeignTechCandidate],
) -> Option<ForeignTechChoice> {
    if context.has_owned_native_yard && (context.refineries == 0 || context.harvesters == 0) {
        return None;
    }
    let mut ordered: Vec<_> = candidates.iter().copied().collect();
    ordered.sort_by_key(|candidate| (
        candidate.yard_order,
        candidate.item.priority(),
        candidate.type_order,
    ));
    ordered.into_iter().find(|candidate| {
        candidate.directly_requires_yard
            && candidate.item_admitted
            && !candidate.already_owned_or_ready
            && candidate.available
            && candidate.native_can_build
            && candidate.producer_available
            && !candidate.in_production
            && (context.free >= candidate.cost
                || context.income_rate.is_some_and(|rate| rate > 0
                    && i64::from(candidate.cost) - i64::from(context.free) <= i64::from(rate)))
    }).map(|candidate| ForeignTechChoice { item: candidate.item, type_id: candidate.type_id })
}

/// Canonical native type IDs protect against duplicate entries in the AI
/// preference list and its resolved prerequisite alternatives.
pub fn distinct_type_ids(candidates: &[CoreCandidateFacts], group: CoreGroup) -> BTreeSet<i64> {
    candidates.iter().filter(|candidate| {
        (candidate.is_preferred_type || candidate.is_group_prerequisite)
            && core_role(candidate.role, group)
    }).map(|candidate| candidate.type_id).collect()
}
