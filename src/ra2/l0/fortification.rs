//! Pure construction selector for useful fixed defenses migrated from
//! `legacy/.../sim/strategy/assist/fortifications.rs`.
//!
//! The host certifies visible threats, compatible occupants, native build
//! legality, safety routes, power reserves and candidate plots. This module
//! keeps the legacy gates and tie-breaking without inventing occupants or
//! issuing entry orders.

pub type Cell = (u16, u16);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FortificationContext {
    pub forces_enabled: bool,
    pub yards: usize,
    pub mobilizing: bool,
    pub recovering_income: bool,
    pub recovering_under_fire: bool,
    pub power_blackout: bool,
    pub visible_enemies: usize,
    pub available_ground_fighters: usize,
    pub mobile_defense_reserve: usize,
    pub free_budget: i32,
}

impl FortificationContext {
    pub fn admits_construction(self) -> bool {
        self.forces_enabled
            && self.yards > 0
            && !self.mobilizing
            && !self.recovering_income
            && !self.recovering_under_fire
            && !self.power_blackout
            && self.visible_enemies > 0
            && self.available_ground_fighters > self.mobile_defense_reserve
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreatenedAsset {
    pub entity: u64,
    pub cell: Cell,
    /// A nearby suitable bunker/garrison already has a chance to cover this
    /// visible front, so another fixed defense is unnecessary.
    pub has_existing_useful_fortification: bool,
    /// At least one eligible compatible occupant is within the legacy
    /// 24-cell screening radius; the site survey narrows this further.
    pub has_reachable_personnel: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FortificationSite {
    pub asset: u64,
    pub type_id: i64,
    pub cost: i32,
    /// Native category, buildability, producer, production and power-reserve
    /// checks, plus a safe useful plot with an actual compatible occupant.
    pub eligible: bool,
    pub useful_contacts: usize,
    pub nearest_personnel_distance: u32,
    pub site: Option<Cell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FortificationChoice {
    pub asset: u64,
    pub type_id: i64,
    pub site: Cell,
}

/// Build at most one real, useful bunker/garrison site. Assets remain in
/// entity order; candidates prefer observed enemy coverage, then lower cost,
/// nearer compatible personnel, and stable native type ID.
pub fn construction_choice(
    context: FortificationContext,
    assets: &[ThreatenedAsset],
    sites: &[FortificationSite],
) -> Option<FortificationChoice> {
    if !context.admits_construction() {
        return None;
    }
    let mut assets: Vec<_> = assets
        .iter()
        .copied()
        .filter(|asset| !asset.has_existing_useful_fortification && asset.has_reachable_personnel)
        .collect();
    assets.sort_by_key(|asset| asset.entity);

    for asset in assets {
        let mut candidates: Vec<_> = sites
            .iter()
            .copied()
            .filter(|site| {
                site.asset == asset.entity
                    && site.eligible
                    && site.cost > 0
                    && site.cost <= context.free_budget
                    && site.site.is_some()
                    && site.useful_contacts > 0
            })
            .collect();
        candidates.sort_by_key(|site| (
            std::cmp::Reverse(site.useful_contacts),
            site.cost,
            site.nearest_personnel_distance,
            site.type_id,
        ));
        if let Some(site) = candidates.first() {
            if let Some(cell) = site.site {
                return Some(FortificationChoice { asset: asset.entity, type_id: site.type_id, site: cell });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> FortificationContext {
        FortificationContext {
            forces_enabled: true,
            yards: 1,
            visible_enemies: 2,
            available_ground_fighters: 8,
            mobile_defense_reserve: 4,
            free_budget: 4_000,
            ..Default::default()
        }
    }

    #[test]
    fn construction_requires_a_live_defense_context_and_spare_mobile_capacity() {
        let asset = ThreatenedAsset { entity: 1, cell: (20, 20), has_existing_useful_fortification: false, has_reachable_personnel: true };
        let site = FortificationSite { asset: 1, type_id: 3, cost: 1_000, eligible: true, useful_contacts: 1, nearest_personnel_distance: 3, site: Some((21, 20)) };
        assert!(construction_choice(context(), &[asset], &[site]).is_some());
        assert!(construction_choice(FortificationContext { visible_enemies: 0, ..context() }, &[asset], &[site]).is_none());
        assert!(construction_choice(FortificationContext { available_ground_fighters: 4, ..context() }, &[asset], &[site]).is_none());
        assert!(construction_choice(FortificationContext { power_blackout: true, ..context() }, &[asset], &[site]).is_none());
    }

    #[test]
    fn construction_needs_a_real_personnel_candidate_and_no_existing_post() {
        let no_personnel = ThreatenedAsset { entity: 1, cell: (20, 20), has_existing_useful_fortification: false, has_reachable_personnel: false };
        let existing = ThreatenedAsset { has_existing_useful_fortification: true, has_reachable_personnel: true, ..no_personnel };
        let site = FortificationSite { asset: 1, type_id: 3, cost: 1_000, eligible: true, useful_contacts: 1, nearest_personnel_distance: 3, site: Some((21, 20)) };
        assert!(construction_choice(context(), &[no_personnel], &[site]).is_none());
        assert!(construction_choice(context(), &[existing], &[site]).is_none());
    }

    #[test]
    fn useful_coverage_then_cost_and_personnel_distance_rank_sites() {
        let asset = ThreatenedAsset { entity: 9, cell: (50, 50), has_existing_useful_fortification: false, has_reachable_personnel: true };
        let sites = [
            FortificationSite { asset: 9, type_id: 1, cost: 1_000, eligible: true, useful_contacts: 2, nearest_personnel_distance: 3, site: Some((49, 50)) },
            FortificationSite { asset: 9, type_id: 2, cost: 900, eligible: true, useful_contacts: 3, nearest_personnel_distance: 8, site: Some((50, 49)) },
            FortificationSite { asset: 9, type_id: 3, cost: 900, eligible: true, useful_contacts: 3, nearest_personnel_distance: 2, site: Some((51, 50)) },
            FortificationSite { asset: 9, type_id: 4, cost: 500, eligible: false, useful_contacts: 9, nearest_personnel_distance: 1, site: Some((50, 51)) },
        ];
        assert_eq!(construction_choice(context(), &[asset], &sites), Some(FortificationChoice { asset: 9, type_id: 3, site: (51, 50) }));
    }

    #[test]
    fn asset_id_order_and_safe_site_evidence_are_preserved() {
        let assets = [
            ThreatenedAsset { entity: 8, cell: (80, 80), has_existing_useful_fortification: false, has_reachable_personnel: true },
            ThreatenedAsset { entity: 3, cell: (30, 30), has_existing_useful_fortification: false, has_reachable_personnel: true },
        ];
        let sites = [
            FortificationSite { asset: 8, type_id: 2, cost: 500, eligible: true, useful_contacts: 2, nearest_personnel_distance: 1, site: Some((80, 81)) },
            FortificationSite { asset: 3, type_id: 1, cost: 500, eligible: true, useful_contacts: 0, nearest_personnel_distance: 1, site: Some((30, 31)) },
        ];
        assert_eq!(construction_choice(context(), &assets, &sites), Some(FortificationChoice { asset: 8, type_id: 2, site: (80, 81) }));
    }
}
