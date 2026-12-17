//! Passenger and carrier weapon-value policy migrated from Legacy
//! `assist/combinations.rs`. The host resolves the native Gunner slot,
//! OpenTransportWeapon slots, and target-specific weapon matches.

use super::combat::{WeaponEffect, WeaponMatch};

pub const FRONT_RADIUS_SQUARED: u32 = 32 * 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibleWeaponMatch {
    pub target_id: u64,
    pub distance_squared: u32,
    pub answer: WeaponMatch,
}

#[derive(Clone, Copy, Debug)]
pub struct ProjectedWeapon<'a> {
    pub effect: WeaponEffect,
    pub projectile_known: bool,
    pub damage: i32,
    pub burst: i32,
    pub range_leptons: i32,
    pub rate_of_fire: i32,
    /// One entry per visible target whose native type is known.
    pub visible_matches: &'a [VisibleWeaponMatch],
}

fn generic_weapon_score(weapon: ProjectedWeapon<'_>) -> i64 {
    if weapon.effect != WeaponEffect::Direct || !weapon.projectile_known { return 0; }
    i64::from(weapon.damage.clamp(0, 200))
        .saturating_mul(i64::from(weapon.burst.clamp(1, 8)))
        .saturating_mul(i64::from((weapon.range_leptons / 256).clamp(1, 18)))
        / i64::from(weapon.rate_of_fire.clamp(15, 300))
}

fn target_weapon_score(answer: WeaponMatch) -> i64 {
    let WeaponMatch::Direct(fire) = answer else { return 0; };
    i64::from(fire.output90())
        .saturating_add(i64::from(fire.range_cells().clamp(0, 24)) * 3)
}

/// Best direct-shot value on the visible front. A known but incompatible
/// target prevents substituting the broad unknown-enemy estimate.
pub fn visible_front_score(weapon: ProjectedWeapon<'_>) -> i64 {
    if weapon.effect != WeaponEffect::Direct { return 0; }
    let mut seen = false;
    let mut value = 0i64;
    for target in weapon.visible_matches.iter()
        .filter(|target| target.distance_squared <= FRONT_RADIUS_SQUARED)
    {
        seen = true;
        value = value.max(target_weapon_score(target.answer));
    }
    if seen { value } else { generic_weapon_score(weapon) }
}

fn score_for_target(weapon: Option<ProjectedWeapon<'_>>, target_id: u64) -> i64 {
    let Some(weapon) = weapon.filter(|weapon| weapon.effect == WeaponEffect::Direct) else {
        return 0;
    };
    weapon.visible_matches.iter()
        .find(|target| target.target_id == target_id)
        .map_or(0, |target| target_weapon_score(target.answer))
}

/// Incremental value of the passenger-selected Gunner mode over the empty
/// chassis. Repair, suicide, controller, and other special modes remain zero.
pub fn gunner_gain(
    loaded: ProjectedWeapon<'_>,
    empty: Option<ProjectedWeapon<'_>>,
) -> i64 {
    if loaded.effect != WeaponEffect::Direct { return 0; }
    let mut best = None::<i64>;
    for target in loaded.visible_matches.iter()
        .filter(|target| target.distance_squared <= FRONT_RADIUS_SQUARED)
    {
        let gain = target_weapon_score(target.answer)
            .saturating_sub(score_for_target(empty, target.target_id));
        best = Some(best.map_or(gain, |old| old.max(gain)));
    }
    best.unwrap_or_else(|| generic_weapon_score(loaded)
        .saturating_sub(empty.map_or(0, generic_weapon_score)))
        .max(0)
}

#[derive(Clone, Copy, Debug)]
pub enum PassengerWeapons<'a> {
    None,
    Gunner {
        selected: Option<ProjectedWeapon<'a>>,
        empty: Option<ProjectedWeapon<'a>>,
    },
    OpenTopped {
        /// The explicit OpenTransportWeapon slot, or native primary/secondary
        /// alternatives when no explicit slot is configured.
        candidates: &'a [ProjectedWeapon<'a>],
    },
}

/// Expected incremental direct-shot value of filling one legal carrier seat.
pub fn passenger_value(loadout: PassengerWeapons<'_>) -> i64 {
    match loadout {
        PassengerWeapons::None => 0,
        PassengerWeapons::Gunner { selected: Some(loaded), empty } => {
            gunner_gain(loaded, empty)
        }
        PassengerWeapons::Gunner { selected: None, .. } => 0,
        PassengerWeapons::OpenTopped { candidates } => candidates.iter().copied()
            .map(visible_front_score)
            .max()
            .unwrap_or(0),
    }
}
