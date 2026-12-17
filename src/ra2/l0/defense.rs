//! Rule-projected defensive building capabilities migrated from Legacy
//! `assist/build.rs::armament`, `armed_defenses` and the anti-air branch of
//! `defense_building`. Native RuleSet lookup remains in the host adapter.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponProjection {
    pub never_use: bool,
    pub range_leptons: i32,
    /// `None` means the weapon has no projectile section; Legacy defaults AG=yes.
    pub projectile_aa: Option<bool>,
    pub projectile_ag: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Armed {
    pub anti_air: bool,
    pub anti_ground: bool,
    pub range_cells: i32,
}

pub fn armament(weapons: &[WeaponProjection], leptons_per_cell: i32) -> Armed {
    if leptons_per_cell <= 0 { return Armed::default(); }
    let mut result = Armed::default();
    for weapon in weapons.iter().copied().filter(|w| !w.never_use) {
        result.range_cells = result.range_cells.max(
            weapon.range_leptons.max(0).saturating_add(leptons_per_cell - 1)
                / leptons_per_cell
        );
        match (weapon.projectile_aa, weapon.projectile_ag) {
            (None, None) => result.anti_ground = true,
            (aa, ag) => {
                result.anti_air |= aa.unwrap_or(false);
                result.anti_ground |= ag.unwrap_or(false);
            }
        }
    }
    result
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DefenseCounts {
    pub anti_air_towers: usize,
    pub ring: usize,
}

pub const ANTI_AIR_SHARE: usize = 3;

/// Count only currently observed armed buildings; the construction yard is
/// excluded because it is the base anchor, not part of the defensive ring.
pub fn armed_defenses<I>(buildings: I) -> DefenseCounts
where I: IntoIterator<Item = (bool, bool, Armed)> {
    let mut counts = DefenseCounts::default();
    for (is_building, is_construction_yard, armed) in buildings {
        if !is_building || is_construction_yard || armed.range_cells <= 0 { continue; }
        counts.ring = counts.ring.saturating_add(1);
        if armed.anti_air {
            counts.anti_air_towers = counts.anti_air_towers.saturating_add(1);
        }
    }
    counts
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefenseCandidate {
    pub type_id: i64,
    pub armed: Armed,
    pub cost: i32,
    /// Host-resolved legality, ownership, producer and buildability gates.
    pub eligible: bool,
}

/// Mirrors the urgent anti-air branch in Legacy `defense_building`.
/// The host supplies only candidates that passed native legality and
/// prerequisite checks. Returns the best AA-capable candidate, preferring
/// dual-purpose ground capability and then the more expensive candidate.
pub fn anti_air_choice(
    candidates: &[DefenseCandidate],
    counts: DefenseCounts,
    enemy_air: bool,
    refineries: usize,
) -> Option<i64> {
    let preventive_air_cover = refineries >= 2
        && counts.ring >= 2
        && counts.anti_air_towers == 0;
    if !(enemy_air || preventive_air_cover)
        || counts.anti_air_towers.saturating_mul(ANTI_AIR_SHARE) > counts.ring
    {
        return None;
    }
    candidates.iter()
        .filter(|c| c.eligible && c.armed.anti_air && c.armed.range_cells > 0)
        .max_by_key(|c| (c.armed.anti_ground, c.cost))
        .map(|c| c.type_id)
}


/// Full defensive-building decision facts projected from the current native
/// census and rule list. Candidate order is the native type-array order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DefensePolicyCandidate {
    pub type_id: i64,
    pub armed: Armed,
    pub cost: i32,
    pub eligible: bool,
    pub is_country_special: bool,
    pub owned_count: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DefensePolicyContext {
    pub anti_air_towers: usize,
    pub ring: usize,
    pub refineries: usize,
    pub harvesters: usize,
    pub enemy_air: bool,
    pub country_available: bool,
}

/// Mirrors the complete Legacy `defense_building` decision order:
/// urgent/preventive AA, one-per-three country-exclusive fortifications,
/// then a useful general ring defense. The caller supplies the already
/// resolved candidate list: when the native BaseDefenses list is empty this
/// is the fallback weapon-bearing building list; otherwise it is that list.
pub fn defense_building_choice(
    base_candidates: &[DefensePolicyCandidate],
    class_candidates: &[DefensePolicyCandidate],
    context: DefensePolicyContext,
) -> Option<i64> {
    let aa_due = (context.enemy_air
        || (context.refineries >= 2 && context.ring >= 2
            && context.anti_air_towers == 0))
        && context.anti_air_towers.saturating_mul(ANTI_AIR_SHARE) <= context.ring;

    if aa_due {
        if let Some(choice) = base_candidates.iter()
            .filter(|c| c.eligible && c.armed.anti_air && c.armed.range_cells > 0)
            .max_by_key(|c| (c.armed.anti_ground, c.cost))
        {
            return Some(choice.type_id);
        }
    }

    if context.refineries > 0 && context.harvesters > 0
        && context.ring >= 2 && context.country_available
    {
        let limit = (context.ring / 3).max(1);
        if let Some(choice) = class_candidates.iter()
            .filter(|c| c.eligible && c.is_country_special
                && c.armed.range_cells > 0 && c.armed.anti_ground
                && c.owned_count < limit)
            .max_by_key(|c| (c.armed.range_cells, c.cost))
        {
            return Some(choice.type_id);
        }
    }

    base_candidates.iter()
        .filter(|c| c.eligible && c.armed.range_cells > 0
            && (c.armed.anti_ground || (context.enemy_air && c.armed.anti_air)))
        .max_by_key(|c| (
            c.armed.anti_ground && c.armed.anti_air,
            c.armed.anti_ground,
            c.armed.range_cells,
            std::cmp::Reverse(c.cost),
            c.type_id,
        ))
        .map(|c| c.type_id)
}

/// The legacy special-defense selector uses BaseDefenses when present and its
/// weapon-bearing building fallback otherwise. The caller supplies that
/// already-resolved candidate set, retaining the legacy `CanBuild != No`
/// admission gate and house ownership check.
pub fn specialized_defense_choice(
    candidates: &[DefensePolicyCandidate],
    for_air: bool,
) -> Option<i64> {
    candidates
        .iter()
        .filter(|candidate| {
            candidate.eligible
                && candidate.armed.range_cells > 0
                && if for_air {
                    candidate.armed.anti_air
                } else {
                    candidate.armed.anti_ground
                }
        })
        .max_by_key(|candidate| {
            (
                candidate.armed.anti_air && candidate.armed.anti_ground,
                candidate.armed.range_cells,
                std::cmp::Reverse(candidate.cost),
                candidate.type_id,
            )
        })
        .map(|candidate| candidate.type_id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefenseNeed {
    AntiAir,
    AntiGround,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParallelDefenseFacts {
    pub defense_line_busy: bool,
    pub power_blackout: bool,
    pub defense_request_proposed: bool,
    pub approaching_aircraft: usize,
    pub anti_air_towers: usize,
    pub defensive_ring: usize,
    pub anti_ground_towers: usize,
    pub psychic_threat_near: bool,
    pub refineries: usize,
    pub harvesters: usize,
    pub free_credits: i32,
    pub income_per_minute: Option<i32>,
    pub credits: i32,
    pub emergency_spending: bool,
    pub director_admits_defense: bool,
    pub power_short: bool,
    pub has_recurring_cash_asset: bool,
    pub now: u64,
    pub next_asset_scan: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParallelDefensePlan {
    pub urgent_air: bool,
    pub urgent_ground: bool,
    pub baseline_air: bool,
    pub baseline_ground: bool,
    /// When present, choose this specialized armament before asset/frontier
    /// fallback. `None` lets the native adapter consider those other sources.
    pub preferred_need: Option<DefenseNeed>,
    pub scan_remote_assets: bool,
    pub scan_fortifications: bool,
}

/// Migrates the threat, baseline, and scan-cadence gates in
/// `queue_defense_in_parallel`. The caller supplies observed threats and
/// already-counted defensive structures; queue submission remains host work.
pub fn parallel_defense_plan(f: ParallelDefenseFacts) -> Option<ParallelDefensePlan> {
    if f.defense_line_busy || f.power_blackout || f.defense_request_proposed {
        return None;
    }
    let approaching_air_goal = if f.approaching_aircraft >= 2 { 2 } else { 1 };
    let urgent_air = f.approaching_aircraft > 0
        && f.anti_air_towers < approaching_air_goal;
    let has_ground_tower = f.anti_ground_towers > 0;
    let urgent_ground = f.psychic_threat_near && !has_ground_tower;
    let solvent = f.free_credits >= 2_800
        && (f.income_per_minute.is_some_and(|income| income > 600) || f.credits >= 5_500);
    let prosperous = f.refineries >= 2 && f.harvesters >= 2 && f.free_credits >= 6_000
        && (f.income_per_minute.is_some_and(|income| income >= 900) || f.credits >= 12_000);
    let aa_goal = if prosperous { 3 } else if f.refineries >= 2 { 2 } else { 1 };
    let ground_goal = if prosperous { 3 } else { 1 };
    let baseline_air = solvent && f.anti_air_towers < aa_goal && f.defensive_ring < 9;
    let baseline_ground = solvent && f.anti_ground_towers < ground_goal && f.defensive_ring < 9;
    let asset_income = f.free_credits >= 3_000 && f.has_recurring_cash_asset;

    let mining_recovery_without_cash = (f.refineries == 0 || f.harvesters == 0) && !asset_income;
    let emergency_blocks_speculation = f.emergency_spending && !urgent_air && !urgent_ground;
    let no_permitted_or_funded_fallback = !urgent_air && !urgent_ground
        && !baseline_air && !baseline_ground && !f.director_admits_defense
        && !asset_income && f.free_credits < 4_000;
    if mining_recovery_without_cash || emergency_blocks_speculation
        || no_permitted_or_funded_fallback || f.power_short
    {
        return None;
    }

    let preferred_need = if urgent_air {
        Some(DefenseNeed::AntiAir)
    } else if urgent_ground || (baseline_ground
        && (!baseline_air || f.anti_ground_towers <= f.anti_air_towers))
    {
        Some(DefenseNeed::AntiGround)
    } else if baseline_air {
        Some(DefenseNeed::AntiAir)
    } else if baseline_ground {
        Some(DefenseNeed::AntiGround)
    } else {
        None
    };
    let quiet = !urgent_air && !urgent_ground && !baseline_air && !baseline_ground;
    Some(ParallelDefensePlan {
        urgent_air,
        urgent_ground,
        baseline_air,
        baseline_ground,
        preferred_need,
        scan_remote_assets: quiet && f.now >= f.next_asset_scan,
        scan_fortifications: quiet && f.now % 30 == 0,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DefenseRequestFacts {
    pub line_busy: bool,
    pub power_blackout: bool,
    pub defense_request_proposed: bool,
    pub breaks_power_reserve: bool,
    pub in_production: bool,
    pub request_on_cooldown: bool,
    pub native_buildable: bool,
    pub producer_available: bool,
    pub site_legal: bool,
    pub urgent_air: bool,
    pub urgent_ground: bool,
    pub under_attack: bool,
    pub mobilizing: bool,
    /// A mobilizing house with no known vehicle floor cannot authorize a
    /// speculative defense purchase.
    pub opening_reserve_available: bool,
    pub opening_reserve: i32,
    pub free_credits: i32,
    pub yard_reserve: i32,
    pub quality_reserve: i32,
    pub committed: i32,
    pub price: i32,
}

/// Final pure admission for a request sent to the independent Defense strip.
/// It enforces the same shared-wallet reservation and native/site gates as the
/// Legacy producer path.
pub fn parallel_defense_request_admitted(f: DefenseRequestFacts) -> bool {
    if f.line_busy || f.power_blackout || f.defense_request_proposed
        || f.breaks_power_reserve || f.in_production || f.request_on_cooldown
        || !f.native_buildable || !f.producer_available || !f.site_legal
    {
        return false;
    }
    let urgent = f.urgent_air || f.urgent_ground || f.under_attack;
    let opening_reserve = if f.mobilizing && !urgent {
        if !f.opening_reserve_available { return false; }
        f.opening_reserve.max(0)
    } else {
        0
    };
    let bank = if urgent { 0 } else {
        f.yard_reserve.saturating_add(f.quality_reserve)
    };
    let free = f.free_credits.saturating_sub(bank).saturating_sub(opening_reserve);
    super::strategic_buildings::two_strip_budget_admits(free, f.committed, f.price)
}

pub type Cell = (u16, u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetDefenseAsset {
    pub entity: u64,
    pub cell: Cell,
    /// The asset is outside every home-yard radius or has a visible mobile
    /// threat nearby. The host resolves these facts from current observation.
    pub remote_or_threatened: bool,
    pub directly_threatened: bool,
    pub covered_by_compatible_building: bool,
    pub priority: u8,
}

/// Preserve the Legacy asset order: unthreatened remote assets first, then
/// cash generators, repair/hospital buildings, and other strategic assets.
pub fn asset_priority(cash_generator: bool, hospital: bool, repair: bool) -> u8 {
    if cash_generator {
        4
    } else if hospital || repair {
        3
    } else {
        2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetDefenseStructure {
    pub asset: u64,
    pub type_id: i64,
    pub armed: Armed,
    pub cost: i32,
    /// Native buildability, producer, ownership and power reserve gates.
    pub eligible: bool,
    pub in_production: bool,
    pub air_threat: bool,
    /// The native placement adapter's first candidate within the eight-cell
    /// anchor radius. A missing site cannot consume a production slot.
    pub site: Option<Cell>,
    pub site_within_radius: bool,
    pub site_revealed: bool,
    pub site_safe: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetDefenseChoice {
    pub asset: u64,
    pub type_id: i64,
    pub site: Cell,
}

/// Migrate the remote/public asset defense branch. Candidate buildings are
/// ordered by dual-purpose coverage, range, lower cost, and stable type ID.
/// At most six assets and the best three building types per asset are reviewed,
/// matching the native orchestrator's bounded scan.
pub fn asset_defense_site_choice(
    assets: &[AssetDefenseAsset],
    structures: &[AssetDefenseStructure],
    free: i32,
) -> Option<AssetDefenseChoice> {
    let mut ordered_assets: Vec<_> = assets
        .iter()
        .copied()
        .filter(|asset| asset.remote_or_threatened && !asset.covered_by_compatible_building)
        .collect();
    ordered_assets.sort_by_key(|asset| (
        asset.directly_threatened,
        std::cmp::Reverse(asset.priority),
        asset.entity,
        asset.cell,
    ));

    for asset in ordered_assets.into_iter().take(6) {
        let mut candidates: Vec<_> = structures
            .iter()
            .copied()
            .filter(|candidate| {
                candidate.asset == asset.entity
                    && candidate.eligible
                    && !candidate.in_production
                    && candidate.cost > 0
                    && candidate.cost.saturating_add(800) <= free
                    && candidate.armed.range_cells > 0
                    && if candidate.air_threat {
                        candidate.armed.anti_air
                    } else {
                        candidate.armed.anti_ground
                    }
            })
            .collect();
        candidates.sort_by_key(|candidate| (
            !(candidate.armed.anti_air && candidate.armed.anti_ground),
            std::cmp::Reverse(candidate.armed.range_cells),
            candidate.cost,
            candidate.type_id,
        ));
        for candidate in candidates.into_iter().take(3) {
            if let Some(site) = candidate.site.filter(|_| {
                candidate.site_within_radius && candidate.site_revealed && candidate.site_safe
            }) {
                return Some(AssetDefenseChoice { asset: asset.entity, type_id: candidate.type_id, site });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armament_ignores_never_use_and_uses_legacy_missing_projectile_default() {
        let armed = armament(&[
            WeaponProjection { never_use: true, range_leptons: 900,
                projectile_aa: Some(true), projectile_ag: Some(true) },
            WeaponProjection { never_use: false, range_leptons: 257,
                projectile_aa: None, projectile_ag: None },
        ], 256);
        assert_eq!(armed, Armed { anti_air: false, anti_ground: true, range_cells: 2 });
    }

    #[test]
    fn armament_reads_aa_and_ag_from_projectile_not_weapon_name() {
        let armed = armament(&[
            WeaponProjection { never_use: false, range_leptons: 512,
                projectile_aa: Some(true), projectile_ag: Some(false) },
            WeaponProjection { never_use: false, range_leptons: 256,
                projectile_aa: Some(false), projectile_ag: Some(true) },
        ], 256);
        assert_eq!(armed, Armed { anti_air: true, anti_ground: true, range_cells: 2 });
    }

    #[test]
    fn defensive_ring_excludes_construction_yard_and_unarmed_buildings() {
        let counts = armed_defenses([
            (true, true, Armed { anti_air: true, anti_ground: true, range_cells: 8 }),
            (true, false, Armed { anti_air: true, anti_ground: false, range_cells: 6 }),
            (true, false, Armed { anti_air: false, anti_ground: true, range_cells: 0 }),
            (false, false, Armed { anti_air: true, anti_ground: true, range_cells: 9 }),
        ]);
        assert_eq!(counts, DefenseCounts { anti_air_towers: 1, ring: 1 });
    }

    #[test]
    fn anti_air_choice_requires_air_pressure_or_preventive_two_refinery_ring() {
        let candidates = [
            DefenseCandidate { type_id: 1,
                armed: Armed { anti_air: true, anti_ground: false, range_cells: 5 },
                cost: 1000, eligible: true },
        ];
        let ring = DefenseCounts { anti_air_towers: 0, ring: 2 };
        assert_eq!(anti_air_choice(&candidates, ring, false, 1), None);
        assert_eq!(anti_air_choice(&candidates, ring, false, 2), Some(1));
        assert_eq!(anti_air_choice(&candidates, ring, true, 1), Some(1));
    }

    #[test]
    fn anti_air_mix_obeys_one_in_three_limit_and_prefers_dual_purpose() {
        let candidates = [
            DefenseCandidate { type_id: 1,
                armed: Armed { anti_air: true, anti_ground: false, range_cells: 7 },
                cost: 3000, eligible: true },
            DefenseCandidate { type_id: 2,
                armed: Armed { anti_air: true, anti_ground: true, range_cells: 6 },
                cost: 1500, eligible: true },
            DefenseCandidate { type_id: 3,
                armed: Armed { anti_air: true, anti_ground: true, range_cells: 9 },
                cost: 5000, eligible: false },
        ];
        assert_eq!(anti_air_choice(&candidates,
            DefenseCounts { anti_air_towers: 1, ring: 3 }, true, 2), Some(2));
        assert_eq!(anti_air_choice(&candidates,
            DefenseCounts { anti_air_towers: 1, ring: 2 }, true, 2), None);
    }

    #[test]
    fn full_defense_policy_prioritizes_aa_then_country_special_then_ground_ring() {
        let candidates = [
            DefensePolicyCandidate { type_id: 1,
                armed: Armed { anti_air: true, anti_ground: false, range_cells: 7 },
                cost: 1500, eligible: true,
                is_country_special: false, owned_count: 0 },
            DefensePolicyCandidate { type_id: 2,
                armed: Armed { anti_air: false, anti_ground: true, range_cells: 12 },
                cost: 2500, eligible: true,
                is_country_special: true, owned_count: 0 },
            DefensePolicyCandidate { type_id: 3,
                armed: Armed { anti_air: false, anti_ground: true, range_cells: 8 },
                cost: 1000, eligible: true,
                is_country_special: false, owned_count: 0 },
        ];
        let context = DefensePolicyContext {
            anti_air_towers: 0, ring: 2, refineries: 2,
            harvesters: 2, enemy_air: true, country_available: true,
        };
        assert_eq!(defense_building_choice(&candidates, &candidates, context), Some(1));
        let no_air = DefensePolicyContext { enemy_air: false, anti_air_towers: 1, ..context };
        // The country-exclusive fortification is not necessarily in the
        // shared side-wide BaseDefenses list.
        assert_eq!(defense_building_choice(&[candidates[0], candidates[2]],
            &[candidates[1]], no_air), Some(2));
        let no_country = DefensePolicyContext { country_available: false, ..no_air };
        assert_eq!(defense_building_choice(&[candidates[0],candidates[2]], &[], no_country), Some(3));
    }

    #[test]
    fn full_defense_policy_never_uses_aa_only_for_ground_ring_without_air_pressure() {
        let candidates = [DefensePolicyCandidate {
            type_id: 9, armed: Armed { anti_air: true, anti_ground: false, range_cells: 6 },
            cost: 3000, eligible: true,
            is_country_special: false, owned_count: 0,
        }];
        let context = DefensePolicyContext {
            anti_air_towers: 1, ring: 3, refineries: 3, harvesters: 3,
            enemy_air: false, country_available: false,
        };
        assert_eq!(defense_building_choice(&candidates, &candidates, context), None);
    }


    #[test]
    fn dual_role_tower_remains_ground_eligible_after_aa_quota() {
        let candidates = [DefensePolicyCandidate {
            type_id: 77,
            armed: Armed { anti_air: true, anti_ground: true, range_cells: 8 },
            cost: 1800, eligible: true, is_country_special: false, owned_count: 0,
        }];
        let context = DefensePolicyContext {
            anti_air_towers: 2, ring: 5, refineries: 3, harvesters: 3,
            enemy_air: true, country_available: false,
        };
        // 2 * 3 > 5: the AA branch is suppressed; the dual-role tower remains eligible for the ground ring.
        assert_eq!(defense_building_choice(&candidates, &[], context), Some(77));
    }

    #[test]
    fn country_special_limit_is_one_per_three_ring_defenses_minimum_one() {
        let special = DefensePolicyCandidate {
            type_id: 88,
            armed: Armed { anti_air: false, anti_ground: true, range_cells: 10 },
            cost: 2400, eligible: true, is_country_special: true, owned_count: 1,
        };
        let context = DefensePolicyContext {
            anti_air_towers: 0, ring: 2, refineries: 1, harvesters: 1,
            enemy_air: false, country_available: true,
        };
        assert_eq!(defense_building_choice(&[], &[special], context), None);
        let context = DefensePolicyContext { ring: 3, ..context };
        assert_eq!(defense_building_choice(&[], &[special], context), None);
        let context = DefensePolicyContext { ring: 6, ..context };
        assert_eq!(defense_building_choice(&[], &[special], context), Some(88));
    }

    #[test]
    fn specialized_defense_prefers_dual_coverage_then_range_then_lower_cost() {
        let candidates = [
            DefensePolicyCandidate {
                type_id: 1,
                armed: Armed { anti_air: true, anti_ground: false, range_cells: 10 },
                cost: 900,
                eligible: true,
                is_country_special: false,
                owned_count: 0,
            },
            DefensePolicyCandidate {
                type_id: 2,
                armed: Armed { anti_air: true, anti_ground: true, range_cells: 6 },
                cost: 1500,
                eligible: true,
                is_country_special: false,
                owned_count: 0,
            },
        ];
        assert_eq!(specialized_defense_choice(&candidates, true), Some(2));
        assert_eq!(specialized_defense_choice(&candidates, false), Some(2));
    }

    #[test]
    fn asset_defense_uses_a_real_safe_site_and_keeps_legacy_asset_order() {
        let assets = [
            AssetDefenseAsset { entity: 10, cell: (50, 50), remote_or_threatened: true, directly_threatened: true, covered_by_compatible_building: false, priority: 4 },
            AssetDefenseAsset { entity: 3, cell: (30, 30), remote_or_threatened: true, directly_threatened: false, covered_by_compatible_building: false, priority: 2 },
        ];
        let structures = [
            AssetDefenseStructure { asset: 3, type_id: 8, armed: Armed { anti_air: false, anti_ground: true, range_cells: 8 }, cost: 1000, eligible: true, in_production: false, air_threat: false, site: Some((32, 30)), site_within_radius: true, site_revealed: true, site_safe: true },
            AssetDefenseStructure { asset: 10, type_id: 1, armed: Armed { anti_air: true, anti_ground: true, range_cells: 10 }, cost: 1400, eligible: true, in_production: false, air_threat: false, site: Some((51, 50)), site_within_radius: true, site_revealed: true, site_safe: true },
        ];
        assert_eq!(asset_defense_site_choice(&assets, &structures, 5_000), Some(AssetDefenseChoice { asset: 3, type_id: 8, site: (32, 30) }));
    }

    #[test]
    fn asset_defense_rejects_hidden_unsafe_or_underfunded_sites() {
        let assets = [AssetDefenseAsset { entity: 1, cell: (20, 20), remote_or_threatened: true, directly_threatened: true, covered_by_compatible_building: false, priority: 4 }];
        let candidate = AssetDefenseStructure { asset: 1, type_id: 2, armed: Armed { anti_air: false, anti_ground: true, range_cells: 8 }, cost: 1_500, eligible: true, in_production: false, air_threat: false, site: Some((21, 20)), site_within_radius: true, site_revealed: false, site_safe: true };
        assert_eq!(asset_defense_site_choice(&assets, &[candidate], 5_000), None);
        let candidate = AssetDefenseStructure { site_revealed: true, site_safe: false, ..candidate };
        assert_eq!(asset_defense_site_choice(&assets, &[candidate], 5_000), None);
        assert_eq!(asset_defense_site_choice(&assets, &[candidate], 2_000), None);
        let candidate = AssetDefenseStructure { site_within_radius: false, site_safe: true, ..candidate };
        assert_eq!(asset_defense_site_choice(&assets, &[candidate], 5_000), None);
    }

}

#[cfg(test)]
mod parallel_queue_tests {
    use super::*;

    fn ready_facts() -> ParallelDefenseFacts {
        ParallelDefenseFacts {
            refineries: 2,
            harvesters: 2,
            free_credits: 6_500,
            income_per_minute: Some(1_000),
            credits: 12_500,
            director_admits_defense: true,
            now: 60,
            next_asset_scan: 60,
            ..ParallelDefenseFacts::default()
        }
    }

    #[test]
    fn queue_plan_prioritizes_urgent_air_and_ground_then_baseline_mix() {
        let mut facts = ready_facts();
        facts.approaching_aircraft = 2;
        let plan = parallel_defense_plan(facts).unwrap();
        assert!(plan.urgent_air);
        assert_eq!(plan.preferred_need, Some(DefenseNeed::AntiAir));

        facts.approaching_aircraft = 0;
        facts.psychic_threat_near = true;
        let plan = parallel_defense_plan(facts).unwrap();
        assert!(plan.urgent_ground);
        assert_eq!(plan.preferred_need, Some(DefenseNeed::AntiGround));

        facts.psychic_threat_near = false;
        facts.anti_air_towers = 0;
        facts.anti_ground_towers = 3;
        let plan = parallel_defense_plan(facts).unwrap();
        assert!(plan.baseline_air);
        assert_eq!(plan.preferred_need, Some(DefenseNeed::AntiAir));
    }

    #[test]
    fn emergency_spending_suppresses_speculative_queue_but_not_urgent_air() {
        let mut facts = ParallelDefenseFacts {
            emergency_spending: true,
            director_admits_defense: false,
            free_credits: 1_000,
            refineries: 1,
            harvesters: 1,
            ..ParallelDefenseFacts::default()
        };
        assert_eq!(parallel_defense_plan(facts), None);
        facts.approaching_aircraft = 1;
        let plan = parallel_defense_plan(facts).unwrap();
        assert!(plan.urgent_air);
        assert_eq!(plan.preferred_need, Some(DefenseNeed::AntiAir));
    }

    #[test]
    fn quiet_scan_cadence_and_queue_budget_gates_match_legacy() {
        let facts = ParallelDefenseFacts {
            refineries: 1,
            harvesters: 1,
            free_credits: 4_000,
            director_admits_defense: true,
            now: 60,
            next_asset_scan: 60,
            ..ParallelDefenseFacts::default()
        };
        let plan = parallel_defense_plan(facts).unwrap();
        assert_eq!(plan.preferred_need, None);
        assert!(plan.scan_remote_assets && plan.scan_fortifications);
        assert!(!parallel_defense_plan(ParallelDefenseFacts { power_short: true, ..facts }).is_some());

        let request = DefenseRequestFacts {
            native_buildable: true,
            producer_available: true,
            site_legal: true,
            free_credits: 8_000,
            yard_reserve: 1_000,
            quality_reserve: 1_000,
            committed: 2_000,
            price: 3_000,
            ..DefenseRequestFacts::default()
        };
        assert!(parallel_defense_request_admitted(request));
        assert!(!parallel_defense_request_admitted(DefenseRequestFacts {
            line_busy: true, ..request
        }));
        assert!(!parallel_defense_request_admitted(DefenseRequestFacts {
            mobilizing: true, opening_reserve_available: false, ..request
        }));
        assert!(parallel_defense_request_admitted(DefenseRequestFacts {
            mobilizing: true, urgent_air: true, opening_reserve_available: false,
            yard_reserve: 4_000, quality_reserve: 4_000, ..request
        }));
    }
}
