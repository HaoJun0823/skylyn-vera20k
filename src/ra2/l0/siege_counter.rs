//! Rule-projected weapon effectiveness for Site Risk and siege-counter decisions.
//!
//! This module deliberately does not parse INI or query a live engine. The
//! native adapter resolves the current RuleSet into these typed facts; this
//! pure layer preserves the legacy decision semantics and is independently
//! testable.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarheadProjection {
    pub mind_control: bool,
    pub locomotor: bool,
    pub ivan_bomb: bool,
    pub parasite: bool,
    pub bomb_disarm: bool,
    pub temporal: bool,
    pub can_fire: bool,
    /// Positive target-specific interaction multiplier, scaled by 1000.
    pub multiplier_milli: u32,
}

impl WarheadProjection {
    pub fn damages_target(self) -> bool {
        !self.mind_control && !self.locomotor && !self.ivan_bomb
            && !self.parasite && !self.bomb_disarm && !self.temporal
            && self.can_fire && self.multiplier_milli > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectileProjection {
    pub anti_ground: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponProjection {
    pub never_use: bool,
    pub suicide: bool,
    pub damage: i32,
    pub spawner: bool,
    pub range_leptons: i32,
    pub minimum_range_leptons: i32,
    pub anti_ground_projectile: bool,
    pub warhead: Option<WarheadProjection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissileProjection {
    pub damage: i32,
    pub warhead: Option<WarheadProjection>,
}


/// Legacy `mind_control_reach`: any usable weapon with a Mind Control
/// Warhead contributes its maximum rounded-up range. Unlike ground damage,
/// it does not require positive weapon damage or an AG projectile.
pub fn mind_control_reach(
    weapons: &[(WeaponProjection, LauncherProjection)],
    leptons_per_cell: i32,
) -> Option<i32> {
    if leptons_per_cell <= 0 { return None; }
    weapons.iter().filter_map(|(weapon, _launcher)| {
        if weapon.never_use
            || !weapon.warhead.is_some_and(|head| head.mind_control)
        {
            return None;
        }
        Some(max_range_cells(weapon.range_leptons, leptons_per_cell))
    }).max()
}

/// Engine-independent facts needed to mirror Legacy `dangerous_battery` and
/// `battery_reach`. `mind_control_reach: Some(0)` still identifies a control
/// building, matching the Legacy Option-based classification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatteryRulesProjection {
    pub is_building: bool,
    pub is_base_defense: bool,
    pub mind_control_reach: Option<i32>,
    pub weapons: Vec<(WeaponProjection, LauncherProjection)>,
}

impl BatteryRulesProjection {
    /// Build a complete battery projection from the weapon facts resolved for
    /// this object. Mind Control classification is derived from the same
    /// observed weapon list, preventing callers from forgetting the control
    /// envelope while still keeping native RuleSet lookup outside this crate.
    pub fn from_weapons(
        is_building: bool,
        is_base_defense: bool,
        weapons: Vec<(WeaponProjection, LauncherProjection)>,
        leptons_per_cell: i32,
    ) -> Self {
        let mind_control_reach = mind_control_reach(&weapons, leptons_per_cell);
        Self { is_building, is_base_defense, mind_control_reach, weapons }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatteryAssessment {
    pub dangerous: bool,
    pub reach: i32,
}

/// Legacy `ground_reach`: this is the generic AG battery envelope, not
/// target-armour-specific damage. Keep it distinct from `valid_ground_reach`.
pub fn battery_ground_reach(
    weapons: &[(WeaponProjection, LauncherProjection)],
    leptons_per_cell: i32,
) -> i32 {
    if leptons_per_cell <= 0 { return 0; }
    weapons.iter().filter_map(|(weapon, _launcher)| {
        if weapon.never_use || weapon.damage <= 0 || !weapon.anti_ground_projectile {
            return None;
        }
        let range = max_range_cells(weapon.range_leptons, leptons_per_cell);
        (range > 0).then_some(range)
    }).max().unwrap_or(0)
}

/// Mirrors Legacy `dangerous_battery` and `battery_reach` exactly at the
/// projection boundary. Power/operational state is deliberately absent:
/// temporarily unpowered batteries still constrain long-term settlement.
pub fn assess_battery(
    facts: &BatteryRulesProjection,
    leptons_per_cell: i32,
) -> BatteryAssessment {
    let control = facts.mind_control_reach.unwrap_or(0);
    BatteryAssessment {
        dangerous: facts.is_building
            && (facts.is_base_defense || facts.mind_control_reach.is_some()),
        reach: battery_ground_reach(&facts.weapons, leptons_per_cell)
            .max(control.max(0)),
    }
}

/// Resolved launcher rule facts. `spawned_missile` is present only when the
/// launcher's Spawns value resolves to a known missile family in RuleSet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct LauncherProjection {
    pub spawned_missile: Option<MissileProjection>,
}

pub fn max_range_cells(range_leptons: i32, leptons_per_cell: i32) -> i32 {
    if leptons_per_cell <= 0 { return 0; }
    let range = range_leptons.max(0);
    range / leptons_per_cell + i32::from(range % leptons_per_cell != 0)
}

/// Mirrors legacy `effective_ground_warhead`: when a spawner resolves to a
/// missile family, evaluate the missile's real damage/warhead and do not fall
/// back to the launcher's placeholder warhead if that missile is ineffective.
pub fn effective_ground_warhead(
    weapon: WeaponProjection,
    launcher: LauncherProjection,
) -> bool {
    if weapon.spawner {
        if let Some(missile) = launcher.spawned_missile {
            return missile.damage > 0
                && missile.warhead.is_some_and(WarheadProjection::damages_target);
        }
    }
    weapon.warhead.is_some_and(WarheadProjection::damages_target)
}

/// Maximum usable anti-ground reach against this specific target. Gunners
/// are excluded from type-level slots because the legacy path resolves their
/// current occupant weapon separately.
fn weapon_ground_reach(
    weapon: WeaponProjection,
    launcher: LauncherProjection,
    leptons_per_cell: i32,
) -> i32 {
    if leptons_per_cell <= 0 || weapon.never_use || weapon.suicide
        || weapon.damage <= 0 || !weapon.anti_ground_projectile
        || !effective_ground_warhead(weapon, launcher)
        || weapon.minimum_range_leptons >= weapon.range_leptons
    {
        return 0;
    }
    max_range_cells(weapon.range_leptons, leptons_per_cell)
}

/// Type-level weapon slots. Gunner is intentionally excluded: its weapon
/// belongs to the current occupant and must be resolved through observation.
pub fn valid_ground_reach(
    gunner: bool,
    weapons: &[(WeaponProjection, LauncherProjection)],
    leptons_per_cell: i32,
) -> i32 {
    if gunner { return 0; }
    weapons.iter().map(|(weapon, launcher)|
        weapon_ground_reach(*weapon, *launcher, leptons_per_cell)
    ).max().unwrap_or(0)
}

/// Resolve a Gunner's current occupant weapon. `None` means no current
/// occupant weapon is positively observed and therefore contributes no reach.
/// Do not pass the Gunner object's weapon slots here.
pub fn occupant_ground_reach(
    occupant_weapon: Option<(WeaponProjection, LauncherProjection)>,
    leptons_per_cell: i32,
) -> i32 {
    occupant_weapon.map_or(0, |(weapon, launcher)|
        weapon_ground_reach(weapon, launcher, leptons_per_cell)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head() -> WarheadProjection {
        WarheadProjection {
            mind_control: false, locomotor: false, ivan_bomb: false,
            parasite: false, bomb_disarm: false, temporal: false,
            can_fire: true, multiplier_milli: 1000,
        }
    }
    fn weapon() -> WeaponProjection {
        WeaponProjection {
            never_use: false, suicide: false, damage: 100, spawner: false,
            range_leptons: 18, minimum_range_leptons: 5,
            anti_ground_projectile: true, warhead: Some(head()),
        }
    }

    #[test]
    fn range_rounds_up_and_clamps_negative_values() {
        assert_eq!(max_range_cells(18, 10), 2);
        assert_eq!(max_range_cells(20, 10), 2);
        assert_eq!(max_range_cells(-1, 10), 0);
        assert_eq!(max_range_cells(20, 0), 0);
    }

    #[test]
    fn spawner_uses_resolved_missile_warhead_not_placeholder() {
        let mut launcher = weapon();
        launcher.spawner = true;
        launcher.warhead = Some(WarheadProjection { can_fire: false, ..head() });
        let resolved = LauncherProjection {
            spawned_missile: Some(MissileProjection { damage: 50, warhead: Some(head()) }),
        };
        assert!(effective_ground_warhead(launcher, resolved));
    }

    #[test]
    fn ineffective_resolved_missile_does_not_fall_back_to_placeholder() {
        let mut launcher = weapon();
        launcher.spawner = true;
        launcher.warhead = Some(head());
        let resolved = LauncherProjection {
            spawned_missile: Some(MissileProjection {
                damage: 50,
                warhead: Some(WarheadProjection { can_fire: false, ..head() }),
            }),
        };
        assert!(!effective_ground_warhead(launcher, resolved));
    }

    #[test]
    fn spawner_without_resolved_family_keeps_normal_weapon_semantics() {
        let mut gun = weapon();
        gun.spawner = true;
        assert!(effective_ground_warhead(gun, LauncherProjection::default()));
    }

    #[test]
    fn valid_reach_applies_projectile_warhead_minimum_range_and_gunner_gates() {
        let good = (weapon(), LauncherProjection::default());
        assert_eq!(valid_ground_reach(false, &[good], 10), 2);
        assert_eq!(valid_ground_reach(true, &[good], 10), 0);

        let mut no_ring = weapon();
        no_ring.minimum_range_leptons = no_ring.range_leptons;
        assert_eq!(valid_ground_reach(false, &[(no_ring, LauncherProjection::default())], 10), 0);

        let mut aa_only = weapon();
        aa_only.anti_ground_projectile = false;
        assert_eq!(valid_ground_reach(false, &[(aa_only, LauncherProjection::default())], 10), 0);
    }

    #[test]
    fn special_warheads_and_zero_interaction_are_not_ground_damage() {
        let mut w = weapon();
        w.warhead = Some(WarheadProjection { mind_control: true, ..head() });
        assert_eq!(valid_ground_reach(false, &[(w, LauncherProjection::default())], 10), 0);
        w.warhead = Some(WarheadProjection { multiplier_milli: 0, ..head() });
        assert_eq!(valid_ground_reach(false, &[(w, LauncherProjection::default())], 10), 0);
    }

    #[test]
    fn gunner_reach_uses_only_current_occupant_weapon() {
        let occupant = weapon();
        assert_eq!(valid_ground_reach(true, &[(occupant, LauncherProjection::default())], 10), 0);
        assert_eq!(
            occupant_ground_reach(Some((occupant, LauncherProjection::default())), 10),
            2
        );
        assert_eq!(occupant_ground_reach(None, 10), 0);
    }

    #[test]
    fn invalid_current_occupant_weapon_does_not_create_gunner_reach() {
        let mut occupant = weapon();
        occupant.never_use = true;
        assert_eq!(
            occupant_ground_reach(Some((occupant, LauncherProjection::default())), 10),
            0
        );
    }


    #[test]
    fn battery_rules_match_legacy_building_and_control_classification() {
        let gun = weapon();
        let base = BatteryRulesProjection {
            is_building: true, is_base_defense: true,
            mind_control_reach: None,
            weapons: vec![(gun, LauncherProjection::default())],
        };
        let assessment = assess_battery(&base, 10);
        assert!(assessment.dangerous);
        assert_eq!(assessment.reach, 2);

        let control_tower = BatteryRulesProjection {
            is_building: true, is_base_defense: false,
            mind_control_reach: Some(7), weapons: Vec::new(),
        };
        let assessment = assess_battery(&control_tower, 10);
        assert!(assessment.dangerous);
        assert_eq!(assessment.reach, 7);

        let mobile_control_unit = BatteryRulesProjection {
            is_building: false, is_base_defense: false,
            mind_control_reach: Some(7), weapons: Vec::new(),
        };
        assert!(!assess_battery(&mobile_control_unit, 10).dangerous);
    }

    #[test]
    fn battery_reach_is_max_of_generic_ground_and_control_range() {
        let gun = weapon();
        let facts = BatteryRulesProjection {
            is_building: true, is_base_defense: true,
            mind_control_reach: Some(1),
            weapons: vec![(gun, LauncherProjection::default())],
        };
        assert_eq!(assess_battery(&facts, 10).reach, 2);

        let facts = BatteryRulesProjection {
            mind_control_reach: Some(9), ..facts
        };
        assert_eq!(assess_battery(&facts, 10).reach, 9);
    }

    #[test]
    fn battery_ground_reach_does_not_apply_target_specific_warhead_filter() {
        let mut gun = weapon();
        gun.warhead = Some(WarheadProjection { can_fire: false, ..head() });
        assert_eq!(battery_ground_reach(&[(gun, LauncherProjection::default())], 10), 2);
        assert_eq!(valid_ground_reach(false, &[(gun, LauncherProjection::default())], 10), 0);
    }


    #[test]
    fn mind_control_reach_uses_warhead_not_damage_or_projectile() {
        let mut control = weapon();
        control.damage = 0;
        control.anti_ground_projectile = false;
        control.warhead = Some(WarheadProjection {
            mind_control: true, ..head()
        });
        assert_eq!(
            mind_control_reach(&[(control, LauncherProjection::default())], 10),
            Some(2)
        );
    }

    #[test]
    fn mind_control_reach_preserves_some_zero_and_excludes_never_use() {
        let mut control = weapon();
        control.range_leptons = 0;
        control.warhead = Some(WarheadProjection {
            mind_control: true, ..head()
        });
        assert_eq!(
            mind_control_reach(&[(control, LauncherProjection::default())], 10),
            Some(0)
        );
        control.never_use = true;
        assert_eq!(
            mind_control_reach(&[(control, LauncherProjection::default())], 10),
            None
        );
    }


    #[test]
    fn battery_projection_derives_mind_control_from_its_weapon_slots() {
        let mut control = weapon();
        control.damage = 0;
        control.anti_ground_projectile = false;
        control.warhead = Some(WarheadProjection {
            mind_control: true, ..head()
        });
        let facts = BatteryRulesProjection::from_weapons(
            true, false, vec![(control, LauncherProjection::default())], 10,
        );
        assert_eq!(facts.mind_control_reach, Some(2));
        let assessment = assess_battery(&facts, 10);
        assert!(assessment.dangerous);
        assert_eq!(assessment.reach, 2);
    }

    #[test]
    fn battery_projection_does_not_classify_mobile_control_units_as_batteries() {
        let mut control = weapon();
        control.warhead = Some(WarheadProjection {
            mind_control: true, ..head()
        });
        let facts = BatteryRulesProjection::from_weapons(
            false, false, vec![(control, LauncherProjection::default())], 10,
        );
        assert_eq!(facts.mind_control_reach, Some(2));
        assert!(!assess_battery(&facts, 10).dangerous);
    }

}
