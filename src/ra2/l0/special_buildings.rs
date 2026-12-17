//! Rule-flag-driven special structure discovery migrated from Legacy
//! `assist/build.rs`. Native RuleSet/Observation resolution remains in the host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StructureRules {
    pub is_building: bool,
    pub unit_repair: bool,
    pub ore_purifier: bool,
    pub factory_plant: bool,
    pub cloning: bool,
    pub powers_unit: bool,
    pub spy_sat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buildability { No, Maybe, Yes }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructureCandidate {
    pub type_id: i64,
    pub cost: i32,
    pub rules: StructureRules,
    /// Native `CanBuild` result. Ordinary selectors accept Maybe or Yes;
    /// SpySat requires exact Yes.
    pub buildability: Buildability,
    /// The structure type itself belongs to this house/side.
    pub house_owns: bool,
    pub producer_available: bool,
    /// The PowersUnit target resolves to a powered unit owned by this house.
    pub powered_unit_owned: bool,
}

fn cheapest<'a>(
    candidates: &'a [StructureCandidate],
    predicate: impl Fn(&StructureCandidate) -> bool,
) -> Option<&'a StructureCandidate> {
    candidates.iter().filter(|c| c.rules.is_building && c.house_owns
        && c.buildability != Buildability::No && predicate(c))
        .min_by_key(|c| (c.cost, c.type_id))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HarvesterCandidate {
    pub type_id: i64,
    pub is_vehicle: bool,
    pub resource_gatherer: bool,
    pub buildability: Buildability,
    pub house_owns: bool,
    pub producer_available: bool,
}

/// Legacy preserves the first native resource-gatherer preference when it is
/// legal. If it is not exactly buildable or lacks a producer, choose the first
/// later legal gatherer; if none is legal, retain the first preference so the
/// caller can report/retry the missing prerequisite instead of losing intent.
pub fn harvester(candidates: &[HarvesterCandidate]) -> Option<i64> {
    let mut eligible = candidates.iter().filter(|c| c.is_vehicle
        && c.resource_gatherer && c.house_owns
        && c.buildability != Buildability::No);
    let preferred = eligible.next()?;
    if preferred.buildability == Buildability::Yes && preferred.producer_available {
        return Some(preferred.type_id);
    }
    eligible.find(|c| c.buildability == Buildability::Yes && c.producer_available)
        .map(|c| c.type_id)
        .or(Some(preferred.type_id))
}

pub fn unit_repair_building(candidates: &[StructureCandidate]) -> Option<i64> {
    candidates.iter().find(|c| c.rules.is_building && c.house_owns
        && c.buildability != Buildability::No && c.rules.unit_repair)
        .map(|c| c.type_id)
}

pub fn ore_purifier_building(candidates: &[StructureCandidate]) -> Option<i64> {
    cheapest(candidates, |c| c.rules.ore_purifier).map(|c| c.type_id)
}

pub fn industrial_plant_building(candidates: &[StructureCandidate]) -> Option<i64> {
    cheapest(candidates, |c| c.rules.factory_plant).map(|c| c.type_id)
}

pub fn cloning_vats_building(candidates: &[StructureCandidate]) -> Option<i64> {
    cheapest(candidates, |c| c.rules.cloning).map(|c| c.type_id)
}

pub fn robot_control_building(candidates: &[StructureCandidate]) -> Option<i64> {
    cheapest(candidates, |c| c.rules.powers_unit && c.powered_unit_owned)
        .map(|c| c.type_id)
}

/// SpySat scans the complete building type array and requires both native
/// `CanBuild::Yes` and a producer, unlike the ordinary optional selectors.
pub fn spy_satellite_building(candidates: &[StructureCandidate]) -> Option<i64> {
    candidates.iter().filter(|c| c.rules.is_building && c.rules.spy_sat
        && c.buildability == Buildability::Yes && c.producer_available)
        .min_by_key(|c| (c.cost, c.type_id)).map(|c| c.type_id)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StructureCounts {
    pub ore_purifiers: usize,
    pub industrial_plants: usize,
    pub cloning_vats: usize,
    pub robot_centres: usize,
    pub spy_satellites: usize,
}

/// Count standing owned structures plus ready-but-not-yet-deployed structures.
/// Each input slice represents a disjoint observation source, mirroring
/// Legacy `own_entities()` plus `ready_buildings()`.
pub fn count_structures(
    standing: &[StructureRules],
    ready: &[StructureRules],
) -> StructureCounts {
    let mut counts = StructureCounts::default();
    for rules in standing.iter().chain(ready.iter()).filter(|r| r.is_building) {
        counts.ore_purifiers += rules.ore_purifier as usize;
        counts.industrial_plants += rules.factory_plant as usize;
        counts.cloning_vats += rules.cloning as usize;
        counts.robot_centres += rules.powers_unit as usize;
        counts.spy_satellites += rules.spy_sat as usize;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: i64, cost: i32, rules: StructureRules) -> StructureCandidate {
        StructureCandidate {
            type_id: id, cost, rules, buildability: Buildability::Yes,
            house_owns: true, producer_available: true, powered_unit_owned: true,
        }
    }

    #[test]
    fn ordinary_special_buildings_are_selected_by_rule_flags_not_names() {
        let mut purifier = StructureRules::default();
        purifier.is_building = true; purifier.ore_purifier = true;
        let mut plant = StructureRules::default();
        plant.is_building = true; plant.factory_plant = true;
        let mut cloning = StructureRules::default();
        cloning.is_building = true; cloning.cloning = true;
        let candidates = [
            candidate(20, 2500, purifier),
            candidate(21, 2000, plant),
            candidate(22, 2500, cloning),
        ];
        assert_eq!(ore_purifier_building(&candidates), Some(20));
        assert_eq!(industrial_plant_building(&candidates), Some(21));
        assert_eq!(cloning_vats_building(&candidates), Some(22));
    }

    #[test]
    fn cheapest_selection_uses_type_id_as_stable_tie_breaker() {
        let mut rules = StructureRules::default();
        rules.is_building = true; rules.ore_purifier = true;
        let candidates = [candidate(9, 1000, rules), candidate(3, 1000, rules)];
        assert_eq!(ore_purifier_building(&candidates), Some(3));
    }

    #[test]
    fn unit_repair_uses_first_building_type_array_match() {
        let mut rules = StructureRules::default();
        rules.is_building = true; rules.unit_repair = true;
        let candidates = [candidate(44, 3000, rules), candidate(12, 1000, rules)];
        assert_eq!(unit_repair_building(&candidates), Some(44));
    }

    #[test]
    fn robot_control_requires_owned_powered_unit_target() {
        let mut rules = StructureRules::default();
        rules.is_building = true; rules.powers_unit = true;
        let mut invalid = candidate(1, 1000, rules);
        invalid.powered_unit_owned = false;
        let valid = candidate(2, 2000, rules);
        assert_eq!(robot_control_building(&[invalid, valid]), Some(2));
    }

    #[test]
    fn spy_sat_requires_exact_buildability_and_a_producer() {
        let mut rules = StructureRules::default();
        rules.is_building = true; rules.spy_sat = true;
        let mut no_build = candidate(1, 1000, rules);
        no_build.buildability = Buildability::Maybe;
        let mut no_factory = candidate(2, 1200, rules);
        no_factory.producer_available = false;
        let valid = candidate(3, 1500, rules);
        assert_eq!(spy_satellite_building(&[no_build, no_factory, valid]), Some(3));
    }

    #[test]
    fn counts_include_ready_structures_and_exclude_non_buildings() {
        let mut a = StructureRules::default();
        a.is_building = true; a.ore_purifier = true; a.powers_unit = true;
        let mut b = StructureRules::default();
        b.is_building = true; b.spy_sat = true; b.cloning = true;
        let mut non_building = a; non_building.is_building = false;
        let counts = count_structures(&[a, non_building], &[b]);
        assert_eq!(counts, StructureCounts {
            ore_purifiers: 1, industrial_plants: 0, cloning_vats: 1,
            robot_centres: 1, spy_satellites: 1,
        });
    }

    #[test]
    fn non_building_candidates_never_win_special_structure_selection() {
        let mut rules = StructureRules::default();
        rules.ore_purifier = true;
        assert_eq!(ore_purifier_building(&[candidate(7, 1, rules)]), None);
    }

    #[test]
    fn ordinary_selectors_accept_maybe_but_require_house_ownership() {
        let mut rules = StructureRules::default();
        rules.is_building = true; rules.ore_purifier = true;
        let mut maybe = candidate(5, 1500, rules);
        maybe.buildability = Buildability::Maybe;
        let mut foreign = candidate(1, 500, rules);
        foreign.house_owns = false;
        assert_eq!(ore_purifier_building(&[foreign, maybe]), Some(5));
    }


    #[test]
    fn harvester_preserves_preferred_candidate_then_uses_legal_fallback() {
        let candidates = [
            HarvesterCandidate { type_id: 10, is_vehicle: true,
                resource_gatherer: true, buildability: Buildability::Maybe,
                house_owns: true, producer_available: false },
            HarvesterCandidate { type_id: 11, is_vehicle: true,
                resource_gatherer: true, buildability: Buildability::Yes,
                house_owns: true, producer_available: true },
            HarvesterCandidate { type_id: 12, is_vehicle: false,
                resource_gatherer: true, buildability: Buildability::Yes,
                house_owns: true, producer_available: true },
        ];
        assert_eq!(harvester(&candidates), Some(11));
        let only_preference = &candidates[..1];
        assert_eq!(harvester(only_preference), Some(10));
    }

    #[test]
    fn harvester_skips_foreign_and_non_gatherer_types() {
        let candidates = [
            HarvesterCandidate { type_id: 1, is_vehicle: true,
                resource_gatherer: true, buildability: Buildability::Yes,
                house_owns: false, producer_available: true },
            HarvesterCandidate { type_id: 2, is_vehicle: true,
                resource_gatherer: false, buildability: Buildability::Yes,
                house_owns: true, producer_available: true },
        ];
        assert_eq!(harvester(&candidates), None);
    }


    #[test]
    fn spy_satellite_uses_all_building_types_not_house_owned_class_types() {
        let mut rules = StructureRules::default();
        rules.is_building = true; rules.spy_sat = true;
        let mut foreign = candidate(8, 1000, rules);
        foreign.house_owns = false;
        assert_eq!(spy_satellite_building(&[foreign]), Some(8));
    }

}
