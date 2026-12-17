//! Rule-projected combat doctrine migrated from Legacy `assist/doctrine.rs`.
//! Country labels and retail type IDs are never policy inputs.

pub type Cell = (u16, u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TheaterProfile {
    NoHostiles,
    Duel,
    MultiOpponent,
    MassOpponent,
    Campaign,
}

pub const fn theater_profile(campaign: bool, hostile_houses: usize) -> TheaterProfile {
    if campaign { return TheaterProfile::Campaign; }
    match hostile_houses {
        0 => TheaterProfile::NoHostiles,
        1 => TheaterProfile::Duel,
        2..=7 => TheaterProfile::MultiOpponent,
        _ => TheaterProfile::MassOpponent,
    }
}

impl TheaterProfile {
    pub fn capacity_reserve(self, line_price: i32) -> i32 {
        let waves = match self {
            Self::MultiOpponent => 1,
            Self::MassOpponent => 2,
            _ => 0,
        };
        line_price.max(0).saturating_mul(waves)
    }

    pub const fn new_front_quota(self) -> usize {
        match self {
            Self::NoHostiles => 0,
            Self::Duel => 2,
            Self::MultiOpponent | Self::MassOpponent | Self::Campaign => 1,
        }
    }

    pub fn new_super_loan(self, ground: usize, ready: bool) -> usize {
        if self == Self::NoHostiles { return 0; }
        if ground < 3 { return if ground == 2 && ready { 2 } else { 0 }; }
        let share = match self {
            Self::Duel => ground / 3 * 2 + (ground % 3) * 2 / 3,
            Self::MultiOpponent => ground / 3,
            Self::MassOpponent => ground / 4,
            Self::Campaign => ground / 2,
            Self::NoHostiles => 0,
        };
        share.max(2).min(ground - 1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duty {
    Line,
    Scout,
    Parasite,
    BombPlanter,
    Disposable,
    Radiation,
    Marksman,
    TankHunter,
    Controller,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoctrineCategory {
    Infantry,
    Vehicle,
    Building,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DoctrineWeapon {
    pub never_use: bool,
    pub suicide: bool,
    pub ivan_bomb: bool,
    pub area_fire: bool,
    pub rad_level: i32,
    pub rad_eruption: bool,
    pub radiation: bool,
    pub mind_control: bool,
    pub parasite: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PrimaryMultipliers {
    pub none: f64,
    pub wood: f64,
    pub heavy: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct DoctrineTypeFacts<'a> {
    pub category: DoctrineCategory,
    pub gunner: bool,
    pub ivan: bool,
    pub naval: bool,
    pub deploy_fire: bool,
    pub cost: i32,
    /// Native weapon records. Gunner classification inspects only slot zero.
    pub weapons: &'a [DoctrineWeapon],
    pub primary_multipliers: Option<PrimaryMultipliers>,
}

fn effective_weapons<'a>(facts: DoctrineTypeFacts<'a>) -> &'a [DoctrineWeapon] {
    if facts.gunner { &facts.weapons[..facts.weapons.len().min(1)] } else { facts.weapons }
}

pub fn duty(facts: DoctrineTypeFacts<'_>) -> Duty {
    if facts.category == DoctrineCategory::Building { return Duty::Line; }
    let weapons = effective_weapons(facts);
    if weapons.iter().any(|weapon| !weapon.never_use && weapon.suicide) {
        return Duty::Disposable;
    }
    if facts.ivan || weapons.iter().any(|weapon| !weapon.never_use && weapon.ivan_bomb) {
        return Duty::BombPlanter;
    }
    if weapons.iter().any(|weapon| !weapon.never_use && weapon.area_fire
        && (weapon.rad_level > 0 || weapon.rad_eruption || weapon.radiation))
    {
        return Duty::Radiation;
    }
    if weapons.iter().any(|weapon| !weapon.never_use && weapon.mind_control) {
        return Duty::Controller;
    }
    if weapons.iter().any(|weapon| !weapon.never_use && weapon.parasite) {
        return if facts.category == DoctrineCategory::Vehicle {
            Duty::Parasite
        } else {
            Duty::Scout
        };
    }
    if let Some(multiplier) = facts.primary_multipliers {
        if multiplier.none >= 0.8 && multiplier.wood <= 0.05
            && multiplier.heavy <= 0.1 && facts.category == DoctrineCategory::Infantry
        {
            return Duty::Marksman;
        }
        if multiplier.none <= 0.08 && multiplier.heavy >= 0.3
            && facts.category == DoctrineCategory::Vehicle
        {
            return Duty::TankHunter;
        }
    }
    Duty::Line
}

/// Tactical classification of a live Gunner's one active passenger weapon.
pub fn actor_duty(
    facts: DoctrineTypeFacts<'_>,
    active_gunner_weapon: Option<DoctrineWeapon>,
) -> Duty {
    if !facts.gunner { return duty(facts); }
    let Some(weapon) = active_gunner_weapon else { return duty(facts); };
    if weapon.suicide { Duty::Disposable }
    else if facts.ivan || weapon.ivan_bomb { Duty::BombPlanter }
    else if weapon.area_fire
        && (weapon.rad_level > 0 || weapon.rad_eruption || weapon.radiation)
    { Duty::Radiation }
    else if weapon.mind_control { Duty::Controller }
    else if weapon.parasite { Duty::Parasite }
    else { Duty::Line }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoctrineRosterFacts {
    pub combat: bool,
    pub category: DoctrineCategory,
    pub naval: bool,
    pub duty: Duty,
}

pub fn line_count(units: &[DoctrineRosterFacts]) -> usize {
    units.iter().filter(|unit| unit.combat && !unit.naval
        && matches!(unit.category, DoctrineCategory::Infantry | DoctrineCategory::Vehicle)
        && unit.duty == Duty::Line).count()
}

pub fn allowance(kind: Duty, line: usize) -> usize {
    match kind {
        Duty::Line => usize::MAX,
        Duty::Scout => if line >= 9 { 4 } else { 2 },
        Duty::Parasite => if line < 5 { 0 } else { (1 + line / 14).min(3) },
        Duty::BombPlanter | Duty::Disposable => usize::from(line >= 12),
        Duty::Radiation => if line < 8 { 0 } else if line < 20 { 1 } else { 2 },
        Duty::Marksman => if line < 6 { 0 } else { (1 + line / 14).min(3) },
        Duty::TankHunter => if line < 5 { 0 } else { (1 + line / 10).min(4) },
        Duty::Controller => if line < 6 { 0 } else { (1 + line / 12).min(3) },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProductionDoctrineFacts {
    pub combat_unit: bool,
    pub duty: Duty,
    pub line_units: usize,
    pub held_same_category_and_duty: usize,
    /// A currently visible valuable target with a clear friendly blast area.
    pub valuable_safe_target: bool,
}

pub fn may_produce(facts: ProductionDoctrineFacts) -> bool {
    if !facts.combat_unit || matches!(facts.duty, Duty::Line) { return true; }
    let cap = allowance(facts.duty, facts.line_units);
    cap > 0 && facts.held_same_category_and_duty < cap
        && (!matches!(facts.duty, Duty::Disposable | Duty::BombPlanter)
            || facts.valuable_safe_target)
}

pub fn valuable(
    attacker_cost: i32,
    target_category: DoctrineCategory,
    target_cost: i32,
) -> bool {
    matches!(target_category, DoctrineCategory::Building | DoctrineCategory::Vehicle)
        && target_cost >= attacker_cost.saturating_mul(2).max(500)
}

fn cell_distance(a: Cell, b: Cell) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FriendlyBody {
    pub entity: u64,
    pub cell: Cell,
    pub alive: bool,
    pub spawned: bool,
}

pub fn friends_clear(
    friends: &[FriendlyBody],
    source: Option<u64>,
    site: Cell,
    radius: i32,
) -> bool {
    let bound = radius.clamp(0, 40);
    !friends.iter().any(|friend| friend.alive && Some(friend.entity) != source
        && !friend.spawned && cell_distance(site, friend.cell) <= bound)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlastWeapon {
    pub suicide: bool,
    pub splash_cells_ceil: Option<i32>,
}

pub fn blast_radius(
    kind: Duty,
    weapons: &[BlastWeapon],
    death_weapon_splash: Option<i32>,
    ivan_splash: Option<i32>,
) -> i32 {
    let mut radius = weapons.iter().filter(|weapon| weapon.suicide)
        .map(|weapon| weapon.splash_cells_ceil.unwrap_or(0))
        .max().unwrap_or(0);
    radius = radius.max(death_weapon_splash.unwrap_or(0));
    if kind == Duty::BombPlanter { radius = radius.max(ivan_splash.unwrap_or(0)); }
    radius.clamp(1, 32).saturating_add(1)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RadiationWeapon {
    pub area_fire: bool,
    pub rad_level: i32,
    pub radiation: bool,
    pub splash_cells_ceil: Option<i32>,
}

pub fn radiation_deploy_radius(
    kind: Duty,
    deploy_fire: bool,
    weapons: &[RadiationWeapon],
) -> i32 {
    if kind != Duty::Radiation || !deploy_fire { return 0; }
    weapons.iter().filter(|weapon| weapon.area_fire
        && (weapon.rad_level > 0 || weapon.radiation))
        .map(|weapon| weapon.splash_cells_ceil.unwrap_or(5).max(5).saturating_add(1))
        .max().unwrap_or(0)
}

/// A live Gunner already classified as Radiation uses its active passenger
/// warhead rather than the empty chassis' type records.
pub fn active_gunner_radiation_radius(splash_cells_ceil: Option<i32>) -> i32 {
    splash_cells_ceil.unwrap_or(5).max(5).saturating_add(1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadiationFriend {
    pub entity: u64,
    pub cell: Cell,
    pub alive: bool,
    pub infantry_or_vehicle: bool,
    pub immune: bool,
    pub spawned: bool,
}

pub fn radiation_safe(
    friends: &[RadiationFriend],
    unit: u64,
    cell: Cell,
    radius: i32,
) -> bool {
    radius == 0 || !friends.iter().any(|friend| friend.entity != unit && friend.alive
        && friend.infantry_or_vehicle && !friend.immune && !friend.spawned
        && cell_distance(friend.cell, cell) <= radius)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetDoctrineFacts {
    pub duty: Duty,
    pub attacker_naval: bool,
    pub attacker_cost: i32,
    pub victim_category: DoctrineCategory,
    pub victim_cost: i32,
    pub parasite_reach: i32,
    pub naval_direct_output: u64,
    pub friends_clear: bool,
    pub radiation_safe: bool,
}

/// Semantic permission after native engage/can-hurt checks.
pub fn target_ok(facts: TargetDoctrineFacts) -> bool {
    match facts.duty {
        Duty::Line | Duty::Controller => true,
        Duty::Scout | Duty::Marksman => facts.victim_category == DoctrineCategory::Infantry,
        Duty::Parasite => facts.parasite_reach > 0
            || facts.attacker_naval && facts.naval_direct_output > 0,
        Duty::TankHunter => facts.victim_category == DoctrineCategory::Vehicle,
        Duty::Disposable | Duty::BombPlanter => facts.friends_clear
            && valuable(facts.attacker_cost, facts.victim_category, facts.victim_cost),
        Duty::Radiation => facts.radiation_safe,
    }
}

pub fn preference_penalty(kind: Duty, best_multiplier: f64) -> u8 {
    if kind != Duty::Line { return 0; }
    if best_multiplier >= 0.7 { 0 }
    else if best_multiplier >= 0.4 { 1 }
    else if best_multiplier >= 0.2 { 2 }
    else { 3 }
}
