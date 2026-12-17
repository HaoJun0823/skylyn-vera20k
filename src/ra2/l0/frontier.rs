//! Strategic outpost selection migrated from
//! `legacy/vera20k/src/sim/strategy/assist/frontier.rs`.
//!
//! This module owns only the deterministic policy over already interpreted
//! facts. The host adapter remains responsible for observed yard/ore/refinery
//! positions, local building counts, and the site-risk verdict. It never reads
//! hidden overlay resources or issues production commands.

use std::collections::BTreeMap;

pub type Cell = (u16, u16);

pub const DISTINCT_BASE: i32 = 22;
pub const OUTPOST_RADIUS: i32 = 13;
pub const ORE_SERVICE_RADIUS: i32 = 12;

/// Chebyshev distance, matching RA2's eight-way cell adjacency.
pub fn cell_distance(a: Cell, b: Cell) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}

/// Facts supplied by the observation/census adapter. `known_ore` must contain
/// only deposits the player has actually observed; stage values are preserved
/// but the legacy frontier policy only tests the known cell locations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrontierFacts {
    pub yards: Vec<Cell>,
    pub refineries: Vec<Cell>,
    pub known_ore: BTreeMap<Cell, u8>,
}

/// Choose a distinct construction yard with a known local ore deposit.
/// Refineries are counted per candidate base, not globally.
pub fn remote_yard(facts: &FrontierFacts) -> Option<Cell> {
    let first = *facts.yards.first()?;
    facts.yards.iter().skip(1).copied()
        .filter(|yard| cell_distance(*yard, first) >= DISTINCT_BASE)
        .filter(|yard| facts.known_ore.keys().any(|ore|
            cell_distance(*yard, *ore) <= ORE_SERVICE_RADIUS))
        .min_by_key(|yard| (
            facts.refineries.iter()
                .filter(|bay| cell_distance(**bay, *yard) <= OUTPOST_RADIUS)
                .count(),
            *yard,
        ))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutpostInventory {
    pub resource_destinations: usize,
    pub generators: usize,
    pub vehicle_factories: usize,
    pub base_defenses: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutpostNeed {
    Refinery,
    Power,
    Weapons,
    Defense,
}

/// Preserve the legacy priority and cash gates. `free_credits` is expected to
/// have emergency-income commitments removed by the caller. `settled_site`
/// must be a positive site-risk result; an unsafe or unknown site fails closed.
pub fn construction_need(
    inventory: OutpostInventory,
    free_credits: i32,
    settled_site: bool,
) -> Option<OutpostNeed> {
    if !settled_site {
        return None;
    }
    if inventory.resource_destinations == 0 {
        Some(OutpostNeed::Refinery)
    } else if free_credits >= 3_000 && inventory.generators == 0 {
        Some(OutpostNeed::Power)
    } else if free_credits >= 4_500 && inventory.vehicle_factories == 0 {
        Some(OutpostNeed::Weapons)
    } else if free_credits >= 4_000 && inventory.base_defenses == 0 {
        Some(OutpostNeed::Defense)
    } else {
        None
    }
}

/// A pure recommendation. It does not establish a production commitment.
pub fn recommend(
    facts: &FrontierFacts,
    inventory: OutpostInventory,
    free_credits: i32,
    settled_site: bool,
) -> Option<(OutpostNeed, Cell)> {
    let yard = remote_yard(facts)?;
    let need = construction_need(inventory, free_credits, settled_site)?;
    Some((need, yard))
}

/// Compose the migrated frontier policy with the migrated site-risk kernel.
/// The yard recommendation is emitted only after the candidate cell passes
/// route, direct-fire, mobile-pressure, support, and settlement-margin checks.
pub fn recommend_with_risk(
    facts: &FrontierFacts,
    inventory: OutpostInventory,
    free_credits: i32,
    risk: &super::site_risk::SiteRiskFrame,
    from: Option<Cell>,
    direct_guns: &[super::site_risk::Threat],
    settlement_margin: i32,
) -> Option<(OutpostNeed, Cell)> {
    let yard = remote_yard(facts)?;
    let settled = risk.settled_site(yard, from, direct_guns, settlement_margin);
    let need = construction_need(inventory, free_credits, settled)?;
    Some((need, yard))
}

/// Compose Frontier with the full visible-facts YardSurvey rather than a
/// caller-supplied route boolean. This is the preferred adapter-facing path.
pub fn recommend_with_survey(
    facts: &FrontierFacts,
    inventory: OutpostInventory,
    free_credits: i32,
    survey: &super::site_risk::YardSurvey,
    maker_origin: Option<Cell>,
    settlement_margin: i32,
) -> Option<(OutpostNeed, Cell)> {
    let yard = remote_yard(facts)?;
    let settled = survey.settled_site(maker_origin, yard, settlement_margin);
    let need = construction_need(inventory, free_credits, settled)?;
    Some((need, yard))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outpost_needs_known_ore_and_a_distinct_yard() {
        let mut facts = FrontierFacts {
            yards: vec![(10, 10), (70, 70)],
            ..FrontierFacts::default()
        };
        assert_eq!(remote_yard(&facts), None);
        facts.known_ore.insert((72, 70), 0);
        assert_eq!(remote_yard(&facts), Some((70, 70)));
        facts.yards[1] = (18, 18);
        assert_eq!(remote_yard(&facts), None);
    }

    #[test]
    fn existing_refineries_at_home_do_not_supply_remote_ore() {
        let facts = FrontierFacts {
            yards: vec![(10, 10), (70, 70)],
            refineries: vec![(14, 10), (11, 14), (18, 12)],
            known_ore: BTreeMap::from([((72, 70), 4)]),
        };
        assert_eq!(remote_yard(&facts), Some((70, 70)));
        assert!(facts.refineries.iter()
            .all(|bay| cell_distance(*bay, (70, 70)) > OUTPOST_RADIUS));
    }

    #[test]
    fn remote_yard_prefers_the_site_with_fewer_local_refineries() {
        let facts = FrontierFacts {
            yards: vec![(10, 10), (70, 70), (110, 110)],
            refineries: vec![(71, 70), (111, 110), (112, 110)],
            known_ore: BTreeMap::from([((72, 70), 2), ((110, 112), 2)]),
        };
        assert_eq!(remote_yard(&facts), Some((70, 70)));
    }

    #[test]
    fn construction_need_preserves_legacy_priority_and_cash_gates() {
        let empty = OutpostInventory::default();
        assert_eq!(construction_need(empty, 0, true), Some(OutpostNeed::Refinery));
        let refinery = OutpostInventory { resource_destinations: 1, ..empty };
        assert_eq!(construction_need(refinery, 2_999, true), None);
        assert_eq!(construction_need(refinery, 3_000, true), Some(OutpostNeed::Power));
        let powered = OutpostInventory { resource_destinations: 1, generators: 1, ..empty };
        assert_eq!(construction_need(powered, 4_499, true), Some(OutpostNeed::Defense));
        assert_eq!(construction_need(powered, 4_500, true), Some(OutpostNeed::Weapons));
        let armed = OutpostInventory { resource_destinations: 1, generators: 1,
            vehicle_factories: 1, ..empty };
        assert_eq!(construction_need(armed, 3_999, true), None);
        assert_eq!(construction_need(armed, 4_000, true), Some(OutpostNeed::Defense));
    }

    #[test]
    fn unsafe_or_unknown_site_never_recommends_an_outpost() {
        let facts = FrontierFacts {
            yards: vec![(10, 10), (70, 70)],
            known_ore: BTreeMap::from([((72, 70), 1)]),
            ..FrontierFacts::default()
        };
        assert_eq!(recommend(&facts, OutpostInventory::default(), 10_000, false), None);
    }

    #[test]
    fn frontier_recommendation_uses_the_site_risk_kernel_not_a_bare_boolean() {
        let facts = FrontierFacts {
            yards: vec![(10, 10), (70, 70)],
            known_ore: BTreeMap::from([((72, 70), 1)]),
            ..FrontierFacts::default()
        };
        let inventory = OutpostInventory::default();
        let mut risk = super::super::site_risk::SiteRiskFrame::default();
        // A known route is required when a maker's origin is supplied.
        assert_eq!(recommend_with_risk(&facts, inventory, 10_000, &risk,
            Some((20, 20)), &[], 8), None);
        risk.route_safe = crate::core::Fact::Known(true);
        assert_eq!(recommend_with_risk(&facts, inventory, 10_000, &risk,
            Some((20, 20)), &[], 8), Some((OutpostNeed::Refinery, (70, 70))));
        risk.threats.push(super::super::site_risk::Threat {
            cell: (70, 70), reach: 3, mobile: false
        });
        assert_eq!(recommend_with_risk(&facts, inventory, 10_000, &risk,
            Some((20, 20)), &[], 8), None);
    }


    #[test]
    fn frontier_prefers_full_yard_survey_over_a_bare_settled_flag() {
        let facts = FrontierFacts {
            yards: vec![(10, 10), (70, 70)],
            known_ore: BTreeMap::from([((72, 70), 1)]),
            ..FrontierFacts::default()
        };
        let enemy = [super::super::site_risk::YardEnemyFacts {
            fire: super::super::site_risk::FireEnvelope {
                entity: 9, cell: (40, 40), ground_fire_reach: 5,
                control_reach: 0, building: true, mobile: false,
                operational: true, engineer: false,
            },
            settlement_reach: 5, dangerous_battery: true,
        }];
        let survey = super::super::site_risk::YardSurvey::read(3, 3,
            Some((20, 20)), &enemy, &[]);
        assert_eq!(recommend_with_survey(&facts, OutpostInventory::default(),
            10_000, &survey, Some((20, 20)), 8), None);
        // Without a maker origin, the route constraint is not asserted; the
        // candidate still has to pass direct and future-settlement safety.
        assert_eq!(recommend_with_survey(&facts, OutpostInventory::default(),
            10_000, &survey, None, 8), Some((OutpostNeed::Refinery, (70, 70))));
    }

}
