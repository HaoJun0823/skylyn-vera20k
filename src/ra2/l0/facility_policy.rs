//! Native-fact projections for production/support facility selection migrated
//! from Legacy `assist/build.rs`. RuleSet and map legality are resolved upstream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactoryDomain {
    Aircraft,
    NavalUnit,
    Infantry,
    Vehicle,
    Building,
    Defense,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FactoryCandidate {
    pub type_id: i64,
    pub domain: FactoryDomain,
    pub is_building: bool,
    pub house_owns: bool,
    pub already_owned: bool,
    pub can_build: bool,
    pub producer_available: bool,
    pub naval_site_exists: bool,
    pub available: bool,
}

pub fn missing_line_factory(
    domain: FactoryDomain,
    candidates: &[FactoryCandidate],
) -> Option<i64> {
    if !matches!(domain, FactoryDomain::Aircraft) { return None; }
    let matching: Vec<_> = candidates.iter().filter(|c| c.is_building
        && c.domain == domain && c.house_owns).collect();
    if matching.iter().any(|c| c.already_owned) { return None; }
    matching.into_iter().find(|c| c.available).map(|c| c.type_id)
}

/// A shipyard must be a native UnitType factory, belong to this house, have a
/// producer, be legal now, pass caller-specific admission and have a real
/// coastal/naval site. Candidate order preserves configured shipyard preference.
pub fn naval_factory(candidates: &[FactoryCandidate]) -> Option<i64> {
    candidates.iter().find(|c| c.is_building
        && c.domain == FactoryDomain::NavalUnit
        && c.house_owns && c.can_build && c.producer_available
        && c.naval_site_exists && c.available)
        .map(|c| c.type_id)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StrategicStructureCounts {
    pub ore_purifiers: usize,
    pub industrial_plants: usize,
    pub cloning_vats: usize,
    pub robot_centres: usize,
    pub spy_satellites: usize,
    pub strategic_facilities: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StructureFlags {
    pub is_building: bool,
    pub ore_purifier: bool,
    pub factory_plant: bool,
    pub cloning: bool,
    pub powers_unit: bool,
    pub spy_sat: bool,
    pub strategic_facility: bool,
}

pub fn count_special_structures(
    standing: &[StructureFlags],
    ready: &[StructureFlags],
) -> StrategicStructureCounts {
    let mut out = StrategicStructureCounts::default();
    for f in standing.iter().chain(ready).filter(|f| f.is_building) {
        out.ore_purifiers += usize::from(f.ore_purifier);
        out.industrial_plants += usize::from(f.factory_plant);
        out.cloning_vats += usize::from(f.cloning);
        out.robot_centres += usize::from(f.powers_unit);
        out.spy_satellites += usize::from(f.spy_sat);
        out.strategic_facilities += usize::from(f.strategic_facility);
    }
    out
}

pub fn base_defended(base_defense_count: usize) -> bool {
    base_defense_count > 0
}

pub fn country_special_tokens(owner: &[String], required: &[String], country: &str) -> bool {
    (owner.len() == 1 && owner[0].eq_ignore_ascii_case(country))
        || (!required.is_empty() && required.len() <= 2
            && required.iter().any(|name| name.eq_ignore_ascii_case(country)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn factory(id: i64, domain: FactoryDomain) -> FactoryCandidate {
        FactoryCandidate { type_id: id, domain, is_building: true,
            house_owns: true, already_owned: false, can_build: true,
            producer_available: true, naval_site_exists: true, available: true }
    }

    #[test]
    fn aircraft_factory_is_only_missing_line_factory_selected_by_this_policy() {
        let aircraft = factory(1, FactoryDomain::Aircraft);
        assert_eq!(missing_line_factory(FactoryDomain::Aircraft, &[aircraft]), Some(1));
        assert_eq!(missing_line_factory(FactoryDomain::Vehicle, &[aircraft]), None);
        let owned = FactoryCandidate { already_owned: true, ..aircraft };
        assert_eq!(missing_line_factory(FactoryDomain::Aircraft, &[owned]), None);
    }

    #[test]
    fn naval_factory_requires_native_legality_producer_and_real_coast() {
        let valid = factory(1, FactoryDomain::NavalUnit);
        let no_site = FactoryCandidate { type_id: 2, naval_site_exists: false, ..valid };
        let no_producer = FactoryCandidate { type_id: 3, producer_available: false, ..valid };
        let illegal = FactoryCandidate { type_id: 4, can_build: false, ..valid };
        assert_eq!(naval_factory(&[no_site, no_producer, illegal, valid]), Some(1));
        assert_eq!(naval_factory(&[no_site, no_producer]), None);
    }

    #[test]
    fn configured_naval_candidate_order_is_preserved() {
        let first = factory(9, FactoryDomain::NavalUnit);
        let second = factory(2, FactoryDomain::NavalUnit);
        assert_eq!(naval_factory(&[first, second]), Some(9));
    }

    #[test]
    fn special_structure_counts_include_ready_and_standing_but_not_units() {
        let a = StructureFlags { is_building: true, ore_purifier: true,
            powers_unit: true, strategic_facility: true, ..Default::default() };
        let b = StructureFlags { is_building: true, spy_sat: true,
            cloning: true, factory_plant: true, ..Default::default() };
        let non_building = StructureFlags { ore_purifier: true, ..Default::default() };
        assert_eq!(count_special_structures(&[a, non_building], &[b]),
            StrategicStructureCounts { ore_purifiers: 1, industrial_plants: 1,
                cloning_vats: 1, robot_centres: 1, spy_satellites: 1,
                strategic_facilities: 1 });
    }

    #[test]
    fn base_defense_requires_at_least_one_native_base_defense() {
        assert!(!base_defended(0));
        assert!(base_defended(1));
        assert!(base_defended(12));
    }

    #[test]
    fn national_exclusivity_requires_single_owner_or_small_required_list() {
        assert!(country_special_tokens(&["French".into()], &[], "French"));
        assert!(!country_special_tokens(&["French".into()], &[], "Americans"));
        assert!(!country_special_tokens(&["French".into(), "Germans".into()], &[], "French"));
        assert!(country_special_tokens(&["French".into(), "Germans".into()],
            &["French".into()], "French"));
        assert!(!country_special_tokens(&[], &["French".into(), "Germans".into(),
            "Americans".into()], "French"));
    }
}
