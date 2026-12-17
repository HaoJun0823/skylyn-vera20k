//! Pure site-risk geometry migrated from
//! `legacy/vera20k/src/sim/strategy/assist/site_risk.rs`.
//!
//! This is the policy kernel only. A native observation adapter must provide
//! currently visible threats, rule-derived weapon reach, verified route
//! safety, and eligible local support. Missing/unknown route evidence fails
//! closed; this module never infers hidden enemies or issues orders.

use crate::core::Fact;

pub type Cell = (u16, u16);

pub fn cell_distance(a: Cell, b: Cell) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}

/// A threat envelope already evaluated against the prospective asset's
/// armour and footprint. `reach == 0` may still represent soft mobile
/// engineer pressure, as in the legacy capture/yard policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threat {
    pub cell: Cell,
    pub reach: i32,
    pub mobile: bool,
}

/// A local unit contributes only when the adapter has positively established
/// that it is available, healthy enough, and a ground infantry/vehicle unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Support {
    pub cell: Cell,
    pub eligible: bool,
}

/// Raw census projection for the legacy support rule. Unknown facts never
/// count as defenders. `available` must already include the census' combat,
/// controllability, service, points, maker/harvester and unavailable gates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportSlot { Infantry, Vehicle, Aircraft, Ship, Other }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupportFacts {
    /// Native Census entity identity; used to prevent duplicate support counts.
    pub entity: u64,
    pub cell: Cell,
    pub available: Fact<bool>,
    pub health_permille: Fact<u16>,
    pub slot: Fact<SupportSlot>,
    pub aircraft: Fact<bool>,
}

impl SupportFacts {
    pub fn eligible(&self) -> bool {
        self.available.known() == Some(&true)
            && self.health_permille.known().is_some_and(|hp| (600..=1000).contains(hp))
            && matches!(self.slot.known(), Some(&SupportSlot::Infantry | &SupportSlot::Vehicle))
            && self.aircraft.known() == Some(&false)
    }

    pub fn project(&self) -> Support {
        Support { cell: self.cell, eligible: self.eligible() }
    }
}

/// Inputs for a single observed candidate site. `route_safe` is required only
/// when a maker has a known origin; `Fact::Unknown` is never treated as safe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteRiskFrame {
    pub threats: Vec<Threat>,
    pub settlement_guns: Vec<Threat>,
    pub supports: Vec<Support>,
    pub route_safe: Fact<bool>,
}

impl Default for SiteRiskFrame {
    fn default() -> Self {
        Self {
            threats: Vec::new(),
            settlement_guns: Vec::new(),
            supports: Vec::new(),
            route_safe: Fact::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pressure {
    pub hard: bool,
    pub soft_mobile: usize,
}

pub fn pressure(threats: &[Threat], cell: Cell) -> Pressure {
    let mut result = Pressure::default();
    for threat in threats {
        let distance = cell_distance(threat.cell, cell);
        if threat.reach > 0 && distance <= threat.reach {
            result.hard = true;
        } else if threat.mobile && distance <= threat.reach.saturating_add(5).max(6) {
            result.soft_mobile = result.soft_mobile.saturating_add(1);
        }
    }
    result
}

pub fn support_count(supports: &[Support], cell: Cell) -> usize {
    supports.iter().filter(|unit|
        unit.eligible && cell_distance(unit.cell, cell) <= 10
    ).count()
}

/// Direct weapon coverage is an absolute veto. Nearby mobile pressure is
/// graded and requires one more eligible local defender than pressure sources.
pub fn acceptable(p: Pressure, support: usize) -> bool {
    !p.hard && (p.soft_mobile == 0 || support >= p.soft_mobile.saturating_add(1))
}

impl SiteRiskFrame {
    /// Evaluate a prospective yard/capture site. If `from` is present, a
    /// positively verified route is mandatory. `direct_guns` may contain
    /// already-expanded building-footprint envelopes distinct from mobile
    /// soft pressure.
    pub fn site_safe(
        &self,
        cell: Cell,
        from: Option<Cell>,
        direct_guns: &[Threat],
    ) -> bool {
        let p = pressure(&self.threats, cell);
        let direct = p.hard || direct_guns.iter().any(|gun|
            gun.reach > 0 && cell_distance(gun.cell, cell) <= gun.reach
        );
        let route = from.is_none() || self.route_safe.known() == Some(&true);
        !direct && route && acceptable(p, support_count(&self.supports, cell))
    }

    /// A legal plot is not necessarily a sustainable mining settlement:
    /// known dangerous batteries must also remain outside the settlement
    /// margin around the proposed yard.
    pub fn settled_site(
        &self,
        cell: Cell,
        from: Option<Cell>,
        direct_guns: &[Threat],
        margin: i32,
    ) -> bool {
        self.site_safe(cell, from, direct_guns)
            && self.settlement_guns.iter().all(|gun|
                gun.reach <= 0
                    || cell_distance(gun.cell, cell) > gun.reach.saturating_add(margin.max(0))
            )
    }

    /// Capturing a neutral public asset is urgent: nearby soft pressure does
    /// not impose an escort quota, but direct fire remains an absolute veto.
    /// Ordinary/enemy-owned prizes retain the graded local-support rule.
    pub fn capture_site_safe(
        &self,
        cell: Cell,
        direct_guns: &[Threat],
        neutral_public: bool,
    ) -> bool {
        let p = pressure(&self.threats, cell);
        let direct = p.hard || direct_guns.iter().any(|gun|
            gun.reach > 0 && cell_distance(gun.cell, cell) <= gun.reach
        );
        !direct && (neutral_public
            || acceptable(p, support_count(&self.supports, cell)))
    }
}



/// Rule-derived weapon/control envelope for one currently visible entity.
/// `building` and `operational` are supplied by the native rules/observation
/// adapter; the policy kernel does not inspect hidden object types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FireEnvelope {
    pub entity: u64,
    pub cell: Cell,
    /// Maximum rule-derived ground weapon/control reach against the
    /// prospective victim; the adapter must resolve armour/warhead effects.
    pub ground_fire_reach: i32,
    /// Mind-control reach is independent of direct fire and is ignored for
    /// victims immune to psionics/control.
    pub control_reach: i32,
    pub building: bool,
    pub mobile: bool,
    pub operational: bool,
    pub engineer: bool,
}

impl FireEnvelope {
    /// Resolve the ground-fire component using the migrated autoplay-v4
    /// siege-counter rule kernel. The caller supplies projections resolved
    /// for this exact target armour from the current RuleSet.
    pub fn resolve_ground_weapons(
        &mut self,
        gunner: bool,
        weapons: &[(super::siege_counter::WeaponProjection,
                    super::siege_counter::LauncherProjection)],
        leptons_per_cell: i32,
    ) {
        self.ground_fire_reach = super::siege_counter::valid_ground_reach(
            gunner, weapons, leptons_per_cell,
        );
    }

    /// Resolve the independent control envelope from current weapon facts.
    /// A target immune to mind control receives no control reach; the host
    /// must derive that immunity from the live target rules/traits.
    pub fn resolve_control_weapons(
        &mut self,
        weapons: &[(super::siege_counter::WeaponProjection,
                    super::siege_counter::LauncherProjection)],
        leptons_per_cell: i32,
        target_control_immune: bool,
    ) {
        self.control_reach = if target_control_immune {
            0
        } else {
            super::siege_counter::mind_control_reach(weapons, leptons_per_cell)
                .unwrap_or(0)
        };
    }

    /// Resolve a Gunner using only its currently observed occupant weapon.
    /// Missing occupant/weapon evidence yields zero reach, never a guess from
    /// the Gunner object's type-level weapon records.
    pub fn resolve_gunner_occupant_weapon(
        &mut self,
        occupant_weapon: Option<(super::siege_counter::WeaponProjection,
                                 super::siege_counter::LauncherProjection)>,
        leptons_per_cell: i32,
    ) {
        self.ground_fire_reach = super::siege_counter::occupant_ground_reach(
            occupant_weapon, leptons_per_cell,
        );
    }
}

/// Legacy foundation margin: clamp the larger footprint dimension to 1..=8.
pub fn footprint_margin(width: u16, height: u16) -> i32 {
    i32::from(width.max(height)).clamp(1, 8)
}

/// Clip a straight segment against a Chebyshev square, matching the legacy
/// `tactics::path_enters_control_box` geometry (including boundary contact).
pub fn path_enters_control_box(from: Cell, to: Cell, at: Cell, radius: i32) -> bool {
    let mut first = 0.0_f64;
    let mut last = 1.0_f64;
    for (a, b, center) in [
        (from.0, to.0, at.0),
        (from.1, to.1, at.1),
    ] {
        let start = f64::from(a);
        let change = f64::from(b) - start;
        let low = f64::from(center) - f64::from(radius);
        let high = f64::from(center) + f64::from(radius);
        if change == 0.0 {
            if start < low || start > high { return false; }
        } else {
            let near = ((low - start) / change).min((high - start) / change);
            let far = ((low - start) / change).max((high - start) / change);
            first = first.max(near);
            last = last.min(far);
            if first > last { return false; }
        }
    }
    first <= last
}

/// Rank engineer routes by visible direct-fire/mind-control corridor exposure.
/// This is a risk score, not permission to traverse an unsafe route.
pub fn engineer_route_risk(
    victim_immune_to_control: bool,
    from: Cell,
    to: Cell,
    visible: &[FireEnvelope],
) -> u8 {
    let mut risk = 0u8;
    for enemy in visible {
        if enemy.building && !enemy.operational { continue; }
        let control = if victim_immune_to_control { 0 } else { enemy.control_reach };
        let reach = enemy.ground_fire_reach.max(control);
        if reach <= 0 { continue; }
        let extra = if enemy.building { 3 } else { 7 };
        if path_enters_control_box(from, to, enemy.cell, reach.saturating_add(extra)) {
            risk = risk.saturating_add(if enemy.building { 2 } else { 3 });
        }
    }
    risk
}

/// Identify fixed building blockers for a prospective captured asset. The
/// caller supplies only currently visible entities and the legacy operational
/// rule; public/non-hostile prizes use prospective reach even against a
/// temporarily unpowered building.
pub fn fixed_capture_blockers(
    target: u64,
    target_is_capturable_building: bool,
    target_is_prospective_public_asset: bool,
    target_is_hostile: bool,
    target_is_yard_or_factory: bool,
    width: u16,
    height: u16,
    cell: Cell,
    visible: &[FireEnvelope],
) -> Vec<u64> {
    if !target_is_capturable_building { return Vec::new(); }
    let margin = footprint_margin(width, height).saturating_add(2);
    visible.iter().filter(|enemy| {
        enemy.entity != target && enemy.building
            && (target_is_prospective_public_asset || !target_is_hostile || target_is_yard_or_factory
                || enemy.operational)
            && enemy.ground_fire_reach > 0
            && cell_distance(enemy.cell, cell) <= enemy.ground_fire_reach.saturating_add(margin)
    }).map(|enemy| enemy.entity).collect()
}

/// Identify mobile direct-fire blockers using the captured building footprint.
/// Soft unarmed engineer pressure is deliberately not returned here.
pub fn mobile_capture_fire_blockers(
    target: u64,
    target_is_capturable_building: bool,
    width: u16,
    height: u16,
    cell: Cell,
    visible: &[FireEnvelope],
) -> Vec<u64> {
    if !target_is_capturable_building { return Vec::new(); }
    let margin = footprint_margin(width, height);
    visible.iter().filter(|enemy| {
        enemy.entity != target && !enemy.building && enemy.ground_fire_reach > 0
            && cell_distance(enemy.cell, cell) <= enemy.ground_fire_reach.saturating_add(margin)
    }).map(|enemy| enemy.entity).collect()
}



/// A resolved hard exclusion envelope. Fixed weapons and mind-control
/// corridors use Chebyshev-square coverage; ordinary mobile fire can use the
/// circular segment test below instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Envelope {
    pub at: Cell,
    pub reach: i32,
}

/// Exact integer segment-vs-circle test used for mobile weapon exposure.
/// This avoids treating the four corners of a square as weapon coverage.
pub fn crosses_mobile_range(from: Cell, to: Cell, at: Cell, reach: i32) -> bool {
    let dx = i128::from(to.0) - i128::from(from.0);
    let dy = i128::from(to.1) - i128::from(from.1);
    let ax = i128::from(at.0) - i128::from(from.0);
    let ay = i128::from(at.1) - i128::from(from.1);
    let len = dx * dx + dy * dy;
    let r = i128::from(reach.max(0));
    let dot = ax * dx + ay * dy;
    if len == 0 || dot <= 0 {
        return ax * ax + ay * ay <= r * r;
    }
    if dot >= len {
        return (ax - dx) * (ax - dx) + (ay - dy) * (ay - dy) <= r * r;
    }
    let cross = ax * dy - ay * dx;
    cross * cross <= r * r * len
}

/// Fixed envelopes forbid crossing, except a unit already inside a threat
/// may take a strictly outward escape leg. This mirrors the legacy safety
/// policy and does not grant permission to approach or move laterally.
pub fn safe_leg(guns: &[Envelope], from: Cell, to: Cell, escape: bool) -> bool {
    guns.iter().all(|gun| {
        if !path_enters_control_box(from, to, gun.at, gun.reach) {
            return true;
        }
        let x = i64::from(from.0) - i64::from(gun.at.0);
        let y = i64::from(from.1) - i64::from(gun.at.1);
        let dx = i64::from(to.0) - i64::from(from.0);
        let dy = i64::from(to.1) - i64::from(from.1);
        let outward = (x == 0 && y == 0 && (dx != 0 || dy != 0))
            || (x.abs() >= y.abs() && x * dx > 0)
            || (y.abs() >= x.abs() && y * dy > 0);
        escape && cell_distance(gun.at, from) <= gun.reach
            && outward && cell_distance(gun.at, to) > cell_distance(gun.at, from)
    })
}

/// Evaluate one prospective specialist leg from currently visible, already
/// rule-resolved envelopes. Mobile direct fire uses a circular corridor;
/// fixed fire and mind control use hard square corridors.
pub fn prospective_leg_safe(
    victim_immune_to_control: bool,
    from: Cell,
    to: Cell,
    visible: &[FireEnvelope],
) -> bool {
    let mut fixed = Vec::new();
    let mut mobile = Vec::new();
    for enemy in visible {
        if enemy.building && !enemy.operational {
            continue;
        }
        let control = if victim_immune_to_control { 0 } else { enemy.control_reach };
        if control > 0 {
            fixed.push(Envelope { at: enemy.cell, reach: control.saturating_add(1) });
        }
        if enemy.ground_fire_reach > 0 {
            let fire = Envelope { at: enemy.cell, reach: enemy.ground_fire_reach.saturating_add(1) };
            if enemy.mobile {
                mobile.push(fire);
            } else {
                fixed.push(fire);
            }
        }
    }
    safe_leg(&fixed, from, to, false)
        && !mobile.iter().any(|gun| crosses_mobile_range(from, to, gun.at, gun.reach))
}



/// Rule-normalized facts for one weapon record. The adapter resolves the
/// named weapon, projectile and warhead from the active ruleset; the policy
/// kernel never guesses IDs or looks up hidden object types.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponRuleFacts {
    pub range_leptons: i32,
    pub minimum_range_leptons: i32,
    pub damage: i32,
    pub never_use: bool,
    pub suicide: bool,
    pub spawner: bool,
    pub projectile_is_antiground: bool,
    pub normal_warhead: WarheadInteraction,
}

/// Interaction of a resolved warhead with the prospective target armour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarheadInteraction {
    pub can_fire: bool,
    pub damage_multiplier: f64,
    pub mind_control: bool,
    pub locomotor: bool,
    pub ivan_bomb: bool,
    pub parasite: bool,
    pub bomb_disarm: bool,
    pub temporal: bool,
}

impl WarheadInteraction {
    pub fn damages_ground_target(self) -> bool {
        !self.mind_control && !self.locomotor && !self.ivan_bomb
            && !self.parasite && !self.bomb_disarm && !self.temporal
            && self.can_fire && self.damage_multiplier > 0.0
    }
}

/// Optional actual spawned-missile damage model for a spawner weapon.
/// `None` means the spawn family/parameters were not resolved and the
/// authored weapon warhead fallback must be used, matching the legacy rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnedMissileFacts {
    pub damage: i32,
    pub warhead: WarheadInteraction,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundWeaponFacts {
    pub weapon: WeaponRuleFacts,
    pub spawned_missile: Option<SpawnedMissileFacts>,
}

impl GroundWeaponFacts {
    fn effective_warhead(self) -> bool {
        if self.weapon.spawner {
            if let Some(missile) = self.spawned_missile {
                return missile.damage > 0 && missile.warhead.damages_ground_target();
            }
        }
        self.weapon.normal_warhead.damages_ground_target()
    }

    /// Legacy maximum range is rounded upward in map cells. Minimum range
    /// remains a separate fire-time constraint, not subtracted from max range.
    pub fn max_range_cells(self, leptons_per_cell: i32) -> i32 {
        if leptons_per_cell <= 0 { return 0; }
        let range = self.weapon.range_leptons.max(0);
        range.div_euclid(leptons_per_cell)
            + i32::from(range.rem_euclid(leptons_per_cell) != 0)
    }

    /// A potential ground reach is used for threat envelopes: preserve legacy
    /// eligibility (not never-use, positive damage, AG projectile, compatible
    /// effective warhead) without applying the tactical minimum-range gate.
    pub fn potential_ground_reach(self, leptons_per_cell: i32) -> i32 {
        if self.weapon.never_use || self.weapon.damage <= 0
            || !self.weapon.projectile_is_antiground || !self.effective_warhead() {
            return 0;
        }
        self.max_range_cells(leptons_per_cell)
    }

    /// A usable counter weapon additionally rejects suicide weapons and
    /// weapons whose minimum range is not below their maximum range.
    pub fn valid_ground_reach(self, leptons_per_cell: i32) -> i32 {
        let reach = self.potential_ground_reach(leptons_per_cell);
        if self.weapon.suicide || reach <= 0
            || self.weapon.minimum_range_leptons >= self.weapon.range_leptons {
            0
        } else {
            reach
        }
    }
}

/// A Gunner uses only its currently observed occupant weapon. Authored
/// weapon records are not a substitute for the occupant's actual GetWeapon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WeaponSource<'a> {
    Authored(&'a [GroundWeaponFacts]),
    GunnerObserved {
        occupied_reach_cells: Option<i32>,
        has_compatible_observed_weapon: bool,
        authored_fallback: &'a [GroundWeaponFacts],
    },
}

pub fn weapon_source_ground_reach(
    source: WeaponSource<'_>,
    leptons_per_cell: i32,
    valid_counter_weapon: bool,
) -> i32 {
    let weapons = match source {
        WeaponSource::Authored(weapons) => weapons,
        WeaponSource::GunnerObserved {
            occupied_reach_cells: Some(reach),
            has_compatible_observed_weapon: true,
            ..
        } => return reach.max(0),
        WeaponSource::GunnerObserved { authored_fallback, .. } => authored_fallback,
    };
    weapons.iter().map(|weapon| {
        if valid_counter_weapon {
            weapon.valid_ground_reach(leptons_per_cell)
        } else {
            weapon.potential_ground_reach(leptons_per_cell)
        }
    }).max().unwrap_or(0)
}



/// One currently visible enemy after native rules/observation adaptation.
/// `ground_fire_reach` is already evaluated against the prospective yard's
/// armour; `control_reach` is actor-independent only when the victim is not
/// immune. `dangerous_battery` includes base defenses and control towers even
/// when temporarily unpowered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YardEnemyFacts {
    pub fire: FireEnvelope,
    /// Rule-derived long-term settlement envelope; independent of current
    /// power/operational state and target-specific immediate threat reach.
    pub settlement_reach: i32,
    pub dangerous_battery: bool,
}

impl YardEnemyFacts {
    /// Resolve dangerous-battery classification and settlement reach directly
    /// from the same current weapon projection used for control reach.
    pub fn resolve_battery_weapons(
        &mut self,
        is_building: bool,
        is_base_defense: bool,
        weapons: Vec<(super::siege_counter::WeaponProjection,
                      super::siege_counter::LauncherProjection)>,
        leptons_per_cell: i32,
    ) {
        let facts = super::siege_counter::BatteryRulesProjection::from_weapons(
            is_building, is_base_defense, weapons, leptons_per_cell,
        );
        self.resolve_battery_rules(&facts, leptons_per_cell);
    }

    /// Apply the migrated Legacy battery classifier/reach calculation.
    pub fn resolve_battery_rules(
        &mut self,
        facts: &super::siege_counter::BatteryRulesProjection,
        leptons_per_cell: i32,
    ) {
        let assessment = super::siege_counter::assess_battery(facts, leptons_per_cell);
        self.dangerous_battery = assessment.dangerous;
        self.settlement_reach = assessment.reach;
    }
}

/// One adapter-resolved snapshot for a maker's prospective yard. The adapter
/// must populate `visible_enemies` from the current visible-enemy iterator,
/// never from remembered contacts. `observed_at` binds every fact to a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YardObservationFrame {
    pub observed_at: u64,
    pub maker: u64,
    pub maker_origin: Cell,
    pub yard_width: u16,
    pub yard_height: u16,
    pub visible_enemies: Vec<YardEnemyFacts>,
    pub supports: Vec<SupportFacts>,
}

/// A read-only risk snapshot for one prospective yard and one visible enemy
/// slice. This is the pure-policy counterpart of legacy `YardSurvey::read`.
/// It never queries hidden entities or issues orders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct YardSurvey {
    pub maker_guns: Vec<Envelope>,
    pub threats: Vec<Threat>,
    pub settlement_guns: Vec<Envelope>,
    pub supports: Vec<Support>,
}

impl YardSurvey {
    /// Build a survey only from a same-frame observation. Duplicate enemy
    /// identities and the maker itself are ignored so an adapter cannot
    /// accidentally multiply threat/support pressure by repeated contacts.
    /// `None` means the caller must defer review rather than infer safety.
    pub fn read_current(now: u64, frame: &YardObservationFrame) -> Option<Self> {
        if frame.observed_at != now || frame.yard_width == 0 || frame.yard_height == 0
            || frame.visible_enemies.iter().any(|enemy|
                enemy.fire.ground_fire_reach < 0 || enemy.fire.control_reach < 0)
            || frame.visible_enemies.iter().any(|enemy| enemy.settlement_reach < 0)
            || frame.supports.iter().any(|unit|
                unit.health_permille.known().is_some_and(|hp| *hp > 1000))
        {
            return None;
        }
        let mut enemies_by_id = std::collections::BTreeMap::new();
        for enemy in frame.visible_enemies.iter()
            .filter(|enemy| enemy.fire.entity != frame.maker)
        {
            if let Some(previous) = enemies_by_id.insert(enemy.fire.entity, enemy.clone()) {
                // Conflicting reports for one native identity are not a
                // harmless duplicate: choosing either position/range could
                // hide a threat. Defer this frame instead.
                if previous != *enemy { return None; }
            }
        }
        let enemies: Vec<_> = enemies_by_id.into_values().collect();

        let mut supports_by_id = std::collections::BTreeMap::new();
        for unit in frame.supports.iter().filter(|unit| unit.entity != frame.maker) {
            if let Some(previous) = supports_by_id.insert(unit.entity, unit.clone()) {
                if previous != *unit { return None; }
            }
        }
        let supports: Vec<_> = supports_by_id.into_values().collect();
        Some(Self::read(
            frame.yard_width,
            frame.yard_height,
            Some(frame.maker_origin),
            &enemies,
            &supports,
        ))
    }

    /// Build the complete yard survey from adapter-resolved, currently
    /// visible facts. Footprint dimensions belong to the prospective yard,
    /// not the enemy object. The adapter must exclude stale/hidden contacts.
    pub fn read(
        yard_width: u16,
        yard_height: u16,
        maker_origin: Option<Cell>,
        enemies: &[YardEnemyFacts],
        support_facts: &[SupportFacts],
    ) -> Self {
        let footprint = footprint_margin(yard_width, yard_height);
        let mut result = Self {
            supports: support_facts.iter().map(SupportFacts::project).collect(),
            ..Self::default()
        };
        for enemy in enemies {
            let fire = enemy.fire;
            let active = !fire.building || fire.operational;
            let hard_reach = fire.ground_fire_reach.max(fire.control_reach).max(0);

            // Current route danger follows the observed maker's own safety
            // envelope. A powerless fixed building is not a current gun.
            if maker_origin.is_some() && active && hard_reach > 0 {
                result.maker_guns.push(Envelope {
                    at: fire.cell,
                    reach: hard_reach.saturating_add(1),
                });
            }

            // Yard pressure is target-specific direct fire. Enemy engineers
            // remain soft mobile pressure, not fabricated lethal guns.
            if active && (fire.ground_fire_reach > 0 || fire.mobile && fire.engineer) {
                result.threats.push(Threat {
                    cell: fire.cell,
                    reach: if fire.ground_fire_reach > 0 {
                        fire.ground_fire_reach.saturating_add(footprint)
                    } else { 0 },
                    mobile: fire.mobile,
                });
            }

            // Keep powered-off dangerous batteries in the settlement
            // projection: they may regain power after the yard is deployed.
            if enemy.dangerous_battery && enemy.settlement_reach > 0 {
                result.settlement_guns.push(Envelope {
                    at: fire.cell,
                    reach: enemy.settlement_reach.saturating_add(footprint),
                });
            }
        }
        result
    }

    /// Check a route with the maker's own current envelope. A maker already
    /// inside a fixed danger box may take only a strictly outward escape leg.
    pub fn route(&self, from: Cell, to: Cell) -> bool {
        safe_leg(&self.maker_guns, from, to, true)
    }

    pub fn exposure(&self, cell: Cell) -> usize {
        self.maker_guns.iter()
            .filter(|gun| cell_distance(gun.at, cell) <= gun.reach)
            .count()
    }

    pub fn site(&self, from: Option<Cell>, cell: Cell) -> bool {
        let p = pressure(&self.threats, cell);
        let direct = p.hard || self.maker_guns.iter()
            .any(|gun| cell_distance(gun.at, cell) <= gun.reach);
        let route = from.is_none_or(|origin| self.route(origin, cell));
        !direct && route && acceptable(p, support_count(&self.supports, cell))
    }

    /// A legal deployment plot must also leave room outside known dangerous
    /// battery coverage for a sustainable mining settlement.
    pub fn settled_site(&self, from: Option<Cell>, cell: Cell, margin: i32) -> bool {
        self.site(from, cell) && self.settlement_guns.iter().all(|gun|
            cell_distance(gun.at, cell) > gun.reach.saturating_add(margin.max(0))
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_fire_is_a_veto_even_with_many_escorts() {
        let frame = SiteRiskFrame {
            threats: vec![Threat { cell: (10, 10), reach: 8, mobile: true }],
            supports: (0..8).map(|i| Support {
                cell: (10 + i, 10), eligible: true
            }).collect(),
            ..SiteRiskFrame::default()
        };
        assert!(!frame.site_safe((12, 10), None, &[]));
    }

    #[test]
    fn mobile_pressure_requires_one_more_local_ground_defender() {
        let frame = SiteRiskFrame {
            threats: vec![Threat { cell: (10, 10), reach: 0, mobile: true }],
            supports: vec![Support { cell: (11, 10), eligible: true }],
            ..SiteRiskFrame::default()
        };
        assert!(!frame.site_safe((10, 10), None, &[]));
        let mut enough = frame.clone();
        enough.supports.push(Support { cell: (10, 11), eligible: true });
        assert!(enough.site_safe((10, 10), None, &[]));
    }

    #[test]
    fn route_requires_positive_evidence_when_origin_is_known() {
        let mut frame = SiteRiskFrame::default();
        assert!(!frame.site_safe((20, 20), Some((10, 10)), &[]));
        frame.route_safe = Fact::Known(false);
        assert!(!frame.site_safe((20, 20), Some((10, 10)), &[]));
        frame.route_safe = Fact::Known(true);
        assert!(frame.site_safe((20, 20), Some((10, 10)), &[]));
        assert!(frame.site_safe((20, 20), None, &[]));
    }

    #[test]
    fn settlement_margin_is_stricter_than_basic_site_safety() {
        let frame = SiteRiskFrame {
            settlement_guns: vec![Threat { cell: (10, 10), reach: 5, mobile: false }],
            ..SiteRiskFrame::default()
        };
        assert!(frame.site_safe((20, 10), None, &[]));
        assert!(!frame.settled_site((20, 10), None, &[], 5));
        assert!(frame.settled_site((21, 10), None, &[], 5));
    }

    #[test]
    fn neutral_public_prize_relaxes_only_soft_pressure() {
        let frame = SiteRiskFrame {
            threats: vec![Threat { cell: (10, 10), reach: 0, mobile: true }],
            ..SiteRiskFrame::default()
        };
        assert!(!frame.capture_site_safe((10, 10), &[], false));
        assert!(frame.capture_site_safe((10, 10), &[], true));
        let hard = SiteRiskFrame {
            threats: vec![Threat { cell: (10, 10), reach: 4, mobile: false }],
            ..SiteRiskFrame::default()
        };
        assert!(!hard.capture_site_safe((10, 10), &[], true));
    }

    #[test]
    fn only_eligible_support_within_ten_cells_counts() {
        let support = vec![
            Support { cell: (10, 10), eligible: true },
            Support { cell: (21, 10), eligible: true },
            Support { cell: (11, 10), eligible: false },
        ];
        assert_eq!(support_count(&support, (10, 10)), 1);
    }

    #[test]
    fn path_box_clipping_detects_crossing_even_when_endpoints_are_clear() {
        assert!(path_enters_control_box((0, 10), (20, 10), (10, 10), 2));
        assert!(!path_enters_control_box((0, 0), (5, 0), (10, 10), 2));
        assert!(path_enters_control_box((0, 8), (20, 8), (10, 10), 2));
    }

    #[test]
    fn engineer_route_risk_uses_visible_operational_envelopes() {
        let visible = [
            FireEnvelope { entity: 1, cell: (10, 10), ground_fire_reach: 0, control_reach: 4,
                building: true, mobile: false, operational: false, engineer: false },
            FireEnvelope { entity: 2, cell: (10, 10), ground_fire_reach: 0, control_reach: 4,
                building: false, mobile: true, operational: true, engineer: false },
        ];
        assert_eq!(engineer_route_risk(false, (0, 10), (20, 10), &visible), 3);
        assert_eq!(engineer_route_risk(true, (0, 10), (20, 10), &visible), 0);
        let controller_only = [FireEnvelope { entity: 3, cell: (10, 10),
            ground_fire_reach: 0, control_reach: 5, building: false,
            mobile: true, operational: true, engineer: false }];
        assert_eq!(engineer_route_risk(false, (0, 10), (20, 10), &controller_only), 3);
        assert_eq!(engineer_route_risk(true, (0, 10), (20, 10), &controller_only), 0);
    }

    #[test]
    fn capture_blockers_respect_footprint_and_blackout_policy() {
        let visible = [
            FireEnvelope { entity: 10, cell: (22, 20), ground_fire_reach: 3, control_reach: 0,
                building: true, mobile: false, operational: false, engineer: false },
            FireEnvelope { entity: 11, cell: (20, 20), ground_fire_reach: 2, control_reach: 0,
                building: false, mobile: true, operational: true, engineer: false },
        ];
        // Ordinary hostile military prize: an unpowered fixed building is
        // ignored by legacy policy, but mobile direct fire still blocks.
        assert!(fixed_capture_blockers(99, true, false, true, false,
            3, 3, (20, 20), &visible).is_empty());
        assert_eq!(mobile_capture_fire_blockers(99, true, 3, 3,
            (20, 20), &visible), vec![11]);
        // A public prospective asset must survive restoration of power.
        assert_eq!(fixed_capture_blockers(99, true, true, false, false,
            3, 3, (20, 20), &visible), vec![10]);
    }

    #[test]
    fn footprint_margin_matches_legacy_clamp() {
        assert_eq!(footprint_margin(0, 0), 1);
        assert_eq!(footprint_margin(3, 5), 5);
        assert_eq!(footprint_margin(12, 4), 8);
    }


    #[test]
    fn mobile_range_uses_circle_not_square_corners() {
        assert!(crosses_mobile_range((0, 0), (20, 0), (10, 1), 1));
        assert!(!crosses_mobile_range((0, 0), (20, 0), (10, 2), 1));
        assert!(crosses_mobile_range((0, 0), (0, 0), (0, 0), 0));
    }

    #[test]
    fn safe_leg_allows_only_strict_outward_escape_from_fixed_fire() {
        let guns = [Envelope { at: (10, 10), reach: 4 }];
        assert!(!safe_leg(&guns, (10, 10), (20, 10), false));
        assert!(safe_leg(&guns, (10, 10), (20, 10), true));
        assert!(safe_leg(&guns, (10, 10), (10, 20), true));
        assert!(!safe_leg(&guns, (12, 10), (12, 12), true));
        assert!(!safe_leg(&guns, (20, 10), (10, 10), true));
    }

    #[test]
    fn prospective_leg_separates_fixed_mobile_and_control_envelopes() {
        let mobile = [FireEnvelope { entity: 1, cell: (10, 3),
            ground_fire_reach: 1, control_reach: 0, building: false,
            mobile: true, operational: true, engineer: false }];
        assert!(prospective_leg_safe(false, (0, 0), (20, 0), &mobile));
        let fixed = [FireEnvelope { entity: 2, cell: (10, 2),
            ground_fire_reach: 1, control_reach: 0, building: true,
            mobile: false, operational: true, engineer: false }];
        assert!(!prospective_leg_safe(false, (0, 0), (20, 0), &fixed));
        let controller = [FireEnvelope { entity: 3, cell: (10, 10),
            ground_fire_reach: 0, control_reach: 3, building: true,
            mobile: false, operational: true, engineer: false }];
        assert!(!prospective_leg_safe(false, (0, 10), (20, 10), &controller));
        assert!(prospective_leg_safe(true, (0, 10), (20, 10), &controller));
    }


    fn ordinary_weapon() -> GroundWeaponFacts {
        GroundWeaponFacts {
            weapon: WeaponRuleFacts {
                range_leptons: 10_001,
                minimum_range_leptons: 2_000,
                damage: 100,
                never_use: false,
                suicide: false,
                spawner: false,
                projectile_is_antiground: true,
                normal_warhead: WarheadInteraction {
                    can_fire: true, damage_multiplier: 1.0,
                    mind_control: false, locomotor: false, ivan_bomb: false,
                    parasite: false, bomb_disarm: false, temporal: false,
                },
            },
            spawned_missile: None,
        }
    }

    #[test]
    fn rule_weapon_reach_rounds_up_and_keeps_minimum_range_separate() {
        let weapon = ordinary_weapon();
        assert_eq!(weapon.max_range_cells(1000), 11);
        assert_eq!(weapon.potential_ground_reach(1000), 11);
        assert_eq!(weapon.valid_ground_reach(1000), 11);
        let mut unusable_ring = weapon;
        unusable_ring.weapon.minimum_range_leptons = 10_001;
        assert_eq!(unusable_ring.potential_ground_reach(1000), 11);
        assert_eq!(unusable_ring.valid_ground_reach(1000), 0);
    }

    #[test]
    fn warhead_filter_rejects_non_damage_specials_and_zero_multiplier() {
        let mut weapon = ordinary_weapon();
        weapon.weapon.normal_warhead.mind_control = true;
        assert_eq!(weapon.potential_ground_reach(1000), 0);
        weapon.weapon.normal_warhead.mind_control = false;
        weapon.weapon.normal_warhead.damage_multiplier = 0.0;
        assert_eq!(weapon.potential_ground_reach(1000), 0);
        weapon.weapon.normal_warhead.damage_multiplier = 1.0;
        weapon.weapon.projectile_is_antiground = false;
        assert_eq!(weapon.potential_ground_reach(1000), 0);
    }

    #[test]
    fn spawner_uses_resolved_spawned_missile_warhead() {
        let mut weapon = ordinary_weapon();
        weapon.weapon.spawner = true;
        weapon.weapon.normal_warhead.damage_multiplier = 0.0;
        weapon.spawned_missile = Some(SpawnedMissileFacts {
            damage: 120,
            warhead: WarheadInteraction {
                can_fire: true, damage_multiplier: 0.75,
                mind_control: false, locomotor: false, ivan_bomb: false,
                parasite: false, bomb_disarm: false, temporal: false,
            },
        });
        assert_eq!(weapon.potential_ground_reach(1000), 11);
        weapon.spawned_missile = Some(SpawnedMissileFacts {
            damage: 0, warhead: weapon.weapon.normal_warhead
        });
        assert_eq!(weapon.potential_ground_reach(1000), 0);
    }

    #[test]
    fn gunner_uses_observed_occupant_weapon_before_authored_fallback() {
        let authored = [ordinary_weapon()];
        let source = WeaponSource::GunnerObserved {
            occupied_reach_cells: Some(6),
            has_compatible_observed_weapon: true,
            authored_fallback: &authored,
        };
        assert_eq!(weapon_source_ground_reach(source, 1000, false), 6);
        let unresolved = WeaponSource::GunnerObserved {
            occupied_reach_cells: Some(6),
            has_compatible_observed_weapon: false,
            authored_fallback: &authored,
        };
        assert_eq!(weapon_source_ground_reach(unresolved, 1000, false), 11);
    }


    #[test]
    fn yard_survey_builds_current_route_threat_and_future_settlement_views() {
        let enemies = [
            YardEnemyFacts {
                fire: FireEnvelope { entity: 1, cell: (20, 20),
                    ground_fire_reach: 6, control_reach: 0,
                    building: true, mobile: false, operational: true, engineer: false },
                settlement_reach: 6,
                dangerous_battery: true,
            },
            YardEnemyFacts {
                fire: FireEnvelope { entity: 2, cell: (40, 20),
                    ground_fire_reach: 5, control_reach: 0,
                    building: true, mobile: false, operational: false, engineer: false },
                settlement_reach: 5,
                dangerous_battery: true,
            },
        ];
        let survey = YardSurvey::read(3, 3, Some((5, 20)), &enemies, &[]);
        // Active battery blocks current maker route and yard site.
        assert!(!survey.route((5, 20), (30, 20)));
        assert!(!survey.site(None, (20, 20)));
        // Offline tower is absent from current route danger but retained for
        // future settlement clearance.
        assert!(survey.route((30, 20), (50, 20)));
        assert!(!survey.settled_site(None, (40, 20), 0));
        assert_eq!(survey.settlement_guns.len(), 2);
    }

    #[test]
    fn yard_survey_uses_footprint_and_real_support_projection() {
        let enemy = [YardEnemyFacts {
            fire: FireEnvelope { entity: 1, cell: (10, 10),
                ground_fire_reach: 2, control_reach: 0,
                building: false, mobile: true, operational: true, engineer: false },
            settlement_reach: 0,
            dangerous_battery: false,
        }];
        let support = [
            SupportFacts { entity: 101, cell: (20, 10), available: Fact::Known(true),
                health_permille: Fact::Known(700), slot: Fact::Known(SupportSlot::Infantry),
                aircraft: Fact::Known(false) },
            SupportFacts { entity: 102, cell: (21, 10), available: Fact::Known(true),
                health_permille: Fact::Known(900), slot: Fact::Known(SupportSlot::Aircraft),
                aircraft: Fact::Known(true) },
        ];
        let survey = YardSurvey::read(3, 5, None, &enemy, &support);
        assert_eq!(survey.threats[0].reach, 7);
        assert_eq!(support_count(&survey.supports, (20, 10)), 1);
        assert!(!survey.site(None, (16, 10)));
    }


    #[test]
    fn census_support_projection_preserves_availability_health_and_ground_slot_gates() {
        let make = |available, hp, slot, aircraft| SupportFacts {
            entity: 103, cell: (10, 10), available, health_permille: hp, slot, aircraft
        };
        let yes = make(Fact::Known(true), Fact::Known(600),
            Fact::Known(SupportSlot::Infantry), Fact::Known(false));
        assert!(yes.eligible());
        assert!(make(Fact::Known(true), Fact::Known(599),
            Fact::Known(SupportSlot::Vehicle), Fact::Known(false)).eligible() == false);
        assert!(!make(Fact::Unknown, Fact::Known(900),
            Fact::Known(SupportSlot::Vehicle), Fact::Known(false)).eligible());
        assert!(!make(Fact::Known(true), Fact::Known(900),
            Fact::Known(SupportSlot::Ship), Fact::Known(false)).eligible());
        assert!(!make(Fact::Known(true), Fact::Known(900),
            Fact::Known(SupportSlot::Aircraft), Fact::Known(false)).eligible());
        assert!(!make(Fact::Known(true), Fact::Known(900),
            Fact::Known(SupportSlot::Infantry), Fact::Known(true)).eligible());
    }

    #[test]
    fn current_yard_observation_rejects_stale_or_invalid_footprint() {
        let frame = super::YardObservationFrame {
            observed_at: 10, maker: 1, maker_origin: (4, 4),
            yard_width: 2, yard_height: 2,
            visible_enemies: Vec::new(), supports: Vec::new(),
        };
        assert!(super::YardSurvey::read_current(11, &frame).is_none());
        let mut invalid = frame.clone();
        invalid.yard_width = 0;
        assert!(super::YardSurvey::read_current(10, &invalid).is_none());
    }

    #[test]
    fn current_yard_observation_excludes_maker_and_duplicate_enemy_contacts() {
        let fire = |entity, cell| super::FireEnvelope {
            entity, cell, ground_fire_reach: 4, control_reach: 0,
            building: false, mobile: true, operational: true, engineer: false,
        };
        let frame = super::YardObservationFrame {
            observed_at: 10, maker: 1, maker_origin: (2, 2),
            yard_width: 2, yard_height: 2,
            visible_enemies: vec![
                super::YardEnemyFacts { fire: fire(1, (2, 2)), dangerous_battery: false, settlement_reach: 0,
                },
                super::YardEnemyFacts { fire: fire(9, (20, 20)), dangerous_battery: false, settlement_reach: 0,
                },
                super::YardEnemyFacts { fire: fire(9, (20, 20)), dangerous_battery: false, settlement_reach: 0,
                },
            ],
            supports: vec![
                super::SupportFacts { entity: 1, cell: (2,2), available: crate::core::Fact::Known(true),
                    health_permille: crate::core::Fact::Known(1000), slot: crate::core::Fact::Known(super::SupportSlot::Vehicle),
                    aircraft: crate::core::Fact::Known(false) },
                super::SupportFacts { entity: 12, cell: (20,20), available: crate::core::Fact::Known(true),
                    health_permille: crate::core::Fact::Known(1000), slot: crate::core::Fact::Known(super::SupportSlot::Vehicle),
                    aircraft: crate::core::Fact::Known(false) },
                super::SupportFacts { entity: 12, cell: (20,20), available: crate::core::Fact::Known(true),
                    health_permille: crate::core::Fact::Known(1000), slot: crate::core::Fact::Known(super::SupportSlot::Vehicle),
                    aircraft: crate::core::Fact::Known(false) },
            ],
        };
        let survey = super::YardSurvey::read_current(10, &frame).unwrap();
        assert_eq!(survey.threats.len(), 1);
        assert_eq!(survey.threats[0].cell, (20, 20));
        assert_eq!(survey.supports.len(), 1);
        assert_eq!(survey.supports[0].cell, (20,20));
    }


    #[test]
    fn current_yard_observation_rejects_impossible_rule_ranges_and_health() {
        let mut frame = super::YardObservationFrame {
            observed_at: 10, maker: 1, maker_origin: (2, 2),
            yard_width: 2, yard_height: 2,
            visible_enemies: vec![super::YardEnemyFacts {
                fire: super::FireEnvelope {
                    entity: 9, cell: (20,20), ground_fire_reach: -1,
                    control_reach: 0, building: false, mobile: true,
                    operational: true, engineer: false,
                },
                settlement_reach: 0,
                dangerous_battery: false,
            }],
            supports: Vec::new(),
        };
        assert!(super::YardSurvey::read_current(10, &frame).is_none());

        frame.visible_enemies[0].fire.ground_fire_reach = 4;
        frame.supports.push(super::SupportFacts {
            entity: 12, cell: (4,4), available: crate::core::Fact::Known(true),
            health_permille: crate::core::Fact::Known(1001),
            slot: crate::core::Fact::Known(super::SupportSlot::Vehicle),
            aircraft: crate::core::Fact::Known(false),
        });
        assert!(super::YardSurvey::read_current(10, &frame).is_none());
    }

    #[test]
    fn support_health_above_physical_maximum_is_not_eligible() {
        let unit = super::SupportFacts {
            entity: 12, cell: (4,4), available: crate::core::Fact::Known(true),
            health_permille: crate::core::Fact::Known(1001),
            slot: crate::core::Fact::Known(super::SupportSlot::Vehicle),
            aircraft: crate::core::Fact::Known(false),
        };
        assert!(!unit.eligible());
    }


    #[test]
    fn current_yard_observation_rejects_conflicting_enemy_identity_reports() {
        let fire = |cell| super::FireEnvelope {
            entity: 9, cell, ground_fire_reach: 5, control_reach: 0,
            building: false, mobile: true, operational: true, engineer: false,
        };
        let frame = super::YardObservationFrame {
            observed_at: 10, maker: 1, maker_origin: (2,2),
            yard_width: 2, yard_height: 2,
            visible_enemies: vec![
                super::YardEnemyFacts { fire: fire((20,20)), dangerous_battery: false, settlement_reach: 0,
                },
                super::YardEnemyFacts { fire: fire((30,30)), dangerous_battery: false, settlement_reach: 0,
                },
            ],
            supports: Vec::new(),
        };
        assert!(super::YardSurvey::read_current(10, &frame).is_none());
    }

    #[test]
    fn current_yard_observation_rejects_conflicting_support_identity_reports() {
        let support = |cell| super::SupportFacts {
            entity: 12, cell, available: crate::core::Fact::Known(true),
            health_permille: crate::core::Fact::Known(900),
            slot: crate::core::Fact::Known(super::SupportSlot::Vehicle),
            aircraft: crate::core::Fact::Known(false),
        };
        let frame = super::YardObservationFrame {
            observed_at: 10, maker: 1, maker_origin: (2,2),
            yard_width: 2, yard_height: 2, visible_enemies: Vec::new(),
            supports: vec![support((10,10)), support((40,40))],
        };
        assert!(super::YardSurvey::read_current(10, &frame).is_none());
    }

    #[test]
    fn exact_duplicate_identity_reports_are_collapsed_once() {
        let fire = super::FireEnvelope {
            entity: 9, cell: (20,20), ground_fire_reach: 5, control_reach: 0,
            building: false, mobile: true, operational: true, engineer: false,
        };
        let enemy = super::YardEnemyFacts { fire, dangerous_battery: false, settlement_reach: 0,
        };
        let support = super::SupportFacts {
            entity: 12, cell: (10,10), available: crate::core::Fact::Known(true),
            health_permille: crate::core::Fact::Known(900),
            slot: crate::core::Fact::Known(super::SupportSlot::Vehicle),
            aircraft: crate::core::Fact::Known(false),
        };
        let frame = super::YardObservationFrame {
            observed_at: 10, maker: 1, maker_origin: (2,2),
            yard_width: 2, yard_height: 2,
            visible_enemies: vec![enemy.clone(), enemy],
            supports: vec![support.clone(), support],
        };
        let survey = super::YardSurvey::read_current(10, &frame).unwrap();
        assert_eq!(survey.threats.len(), 1);
        assert_eq!(survey.supports.len(), 1);
    }

}


#[cfg(test)]
mod siege_counter_site_risk_bridge_tests {
    use super::*;
    use crate::ra2::l0::siege_counter::{
        LauncherProjection, WarheadProjection, WeaponProjection,
    };

    #[test]
    fn yard_survey_uses_target_specific_rule_resolved_weapon_reach() {
        let head = WarheadProjection {
            mind_control: false, locomotor: false, ivan_bomb: false,
            parasite: false, bomb_disarm: false, temporal: false,
            can_fire: true, multiplier_milli: 1000,
        };
        let weapon = WeaponProjection {
            never_use: false, suicide: false, damage: 100, spawner: false,
            range_leptons: 180, minimum_range_leptons: 20,
            anti_ground_projectile: true, warhead: Some(head),
        };
        let mut enemy = FireEnvelope {
            entity: 77, cell: (30,30), ground_fire_reach: 0, control_reach: 0,
            building: true, mobile: false, operational: true, engineer: false,
        };
        enemy.resolve_ground_weapons(false, &[(weapon, LauncherProjection::default())], 10);
        assert_eq!(enemy.ground_fire_reach, 18);

        let survey = YardSurvey::read(
            2, 2, Some((2,2)),
            &[YardEnemyFacts { fire: enemy, settlement_reach: 18,
            dangerous_battery: true }],
            &[],
        );
        assert_eq!(survey.threats.len(), 1);
        assert_eq!(survey.threats[0].reach, 20);
        assert_eq!(survey.settlement_guns.len(), 1);
        assert_eq!(survey.settlement_guns[0].reach, 20);
    }

    #[test]
    fn invalid_target_armour_interaction_does_not_create_yard_threat() {
        let head = WarheadProjection {
            mind_control: false, locomotor: false, ivan_bomb: false,
            parasite: false, bomb_disarm: false, temporal: false,
            can_fire: true, multiplier_milli: 0,
        };
        let weapon = WeaponProjection {
            never_use: false, suicide: false, damage: 100, spawner: false,
            range_leptons: 180, minimum_range_leptons: 0,
            anti_ground_projectile: true, warhead: Some(head),
        };
        let mut enemy = FireEnvelope {
            entity: 77, cell: (30,30), ground_fire_reach: 0, control_reach: 0,
            building: true, mobile: false, operational: true, engineer: false,
        };
        enemy.resolve_ground_weapons(false, &[(weapon, LauncherProjection::default())], 10);
        assert_eq!(enemy.ground_fire_reach, 0);
        let survey = YardSurvey::read(
            2, 2, Some((2,2)),
            &[YardEnemyFacts { fire: enemy, settlement_reach: 0,
            dangerous_battery: true }],
            &[],
        );
        assert!(survey.threats.is_empty());
    }

    #[test]
    fn gunner_site_risk_uses_observed_occupant_weapon_only() {
        let head = WarheadProjection {
            mind_control: false, locomotor: false, ivan_bomb: false,
            parasite: false, bomb_disarm: false, temporal: false,
            can_fire: true, multiplier_milli: 1000,
        };
        let weapon = WeaponProjection {
            never_use: false, suicide: false, damage: 100, spawner: false,
            range_leptons: 90, minimum_range_leptons: 0,
            anti_ground_projectile: true, warhead: Some(head),
        };
        let mut gunner = FireEnvelope {
            entity: 88, cell: (20,20), ground_fire_reach: 99, control_reach: 0,
            building: false, mobile: true, operational: true, engineer: false,
        };
        gunner.resolve_gunner_occupant_weapon(
            Some((weapon, LauncherProjection::default())), 10,
        );
        assert_eq!(gunner.ground_fire_reach, 9);
        gunner.resolve_gunner_occupant_weapon(None, 10);
        assert_eq!(gunner.ground_fire_reach, 0);
    }

}

#[cfg(test)]
mod battery_site_risk_bridge_tests {
    use super::*;
    use crate::ra2::l0::siege_counter::{
        BatteryRulesProjection, LauncherProjection, WeaponProjection,
    };

    pub(super) fn fire() -> FireEnvelope {
        FireEnvelope {
            entity: 501, cell: (30,30), ground_fire_reach: 0,
            control_reach: 0, building: true, mobile: false,
            operational: false, engineer: false,
        }
    }

    fn ground_weapon() -> WeaponProjection {
        WeaponProjection {
            never_use: false, suicide: false, damage: 100, spawner: false,
            range_leptons: 100, minimum_range_leptons: 0,
            anti_ground_projectile: true,
            warhead: None,
        }
    }

    #[test]
    fn unpowered_base_defense_remains_in_future_settlement_envelope() {
        let mut enemy = YardEnemyFacts {
            fire: fire(), settlement_reach: 0, dangerous_battery: false,
        };
        enemy.resolve_battery_rules(&BatteryRulesProjection {
            is_building: true, is_base_defense: true,
            mind_control_reach: None,
            weapons: vec![(ground_weapon(), LauncherProjection::default())],
        }, 10);
        assert!(enemy.dangerous_battery);
        assert_eq!(enemy.settlement_reach, 10);

        let survey = YardSurvey::read(2, 2, None, &[enemy], &[]);
        assert!(survey.threats.is_empty());
        assert_eq!(survey.settlement_guns.len(), 1);
        assert_eq!(survey.settlement_guns[0].reach, 12);
    }

    #[test]
    fn non_base_control_building_is_a_dangerous_battery() {
        let mut enemy = YardEnemyFacts {
            fire: fire(), settlement_reach: 0, dangerous_battery: false,
        };
        enemy.resolve_battery_rules(&BatteryRulesProjection {
            is_building: true, is_base_defense: false,
            mind_control_reach: Some(8), weapons: Vec::new(),
        }, 10);
        assert!(enemy.dangerous_battery);
        assert_eq!(enemy.settlement_reach, 8);
        let survey = YardSurvey::read(2, 2, None, &[enemy], &[]);
        assert_eq!(survey.settlement_guns[0].reach, 10);
    }

    #[test]
    fn mobile_control_actor_is_not_a_settlement_battery() {
        let mut enemy = YardEnemyFacts {
            fire: fire(), settlement_reach: 0, dangerous_battery: false,
        };
        enemy.resolve_battery_rules(&BatteryRulesProjection {
            is_building: false, is_base_defense: false,
            mind_control_reach: Some(8), weapons: Vec::new(),
        }, 10);
        assert!(!enemy.dangerous_battery);
        assert_eq!(enemy.settlement_reach, 8);
        let survey = YardSurvey::read(2, 2, None, &[enemy], &[]);
        assert!(survey.settlement_guns.is_empty());
    }

    #[test]
    fn current_observation_rejects_negative_settlement_reach() {
        let frame = YardObservationFrame {
            observed_at: 10, maker: 1, maker_origin: (2,2),
            yard_width: 2, yard_height: 2,
            visible_enemies: vec![YardEnemyFacts {
                fire: fire(), settlement_reach: -1, dangerous_battery: true,
            }],
            supports: Vec::new(),
        };
        assert!(YardSurvey::read_current(10, &frame).is_none());
    }
}

#[cfg(test)]
mod mind_control_site_risk_bridge_tests {
    use super::*;
    use crate::ra2::l0::siege_counter::{LauncherProjection, WarheadProjection, WeaponProjection};

    #[test]
    fn control_weapon_reach_is_independent_and_respects_target_immunity() {
        let control = WeaponProjection {
            never_use: false, suicide: false, damage: 0, spawner: false,
            range_leptons: 170, minimum_range_leptons: 0,
            anti_ground_projectile: false,
            warhead: Some(WarheadProjection {
                mind_control: true, locomotor: false, ivan_bomb: false,
                parasite: false, bomb_disarm: false, temporal: false,
                can_fire: false, multiplier_milli: 0,
            }),
        };
        let mut fire = FireEnvelope {
            entity: 600, cell: (12,12), ground_fire_reach: 0,
            control_reach: 0, building: true, mobile: false,
            operational: true, engineer: false,
        };
        fire.resolve_control_weapons(
            &[(control, LauncherProjection::default())], 10, false,
        );
        assert_eq!(fire.control_reach, 17);
        fire.resolve_control_weapons(
            &[(control, LauncherProjection::default())], 10, true,
        );
        assert_eq!(fire.control_reach, 0);
    }

    #[test]
    fn site_risk_derives_control_battery_without_separate_manual_reach() {
        let control = WeaponProjection {
            never_use: false, suicide: false, damage: 0, spawner: false,
            range_leptons: 80, minimum_range_leptons: 0,
            anti_ground_projectile: false,
            warhead: Some(crate::ra2::l0::siege_counter::WarheadProjection {
                mind_control: true, locomotor: false, ivan_bomb: false,
                parasite: false, bomb_disarm: false, temporal: false,
                can_fire: false, multiplier_milli: 0,
            }),
        };
        let mut enemy = YardEnemyFacts {
            fire: super::battery_site_risk_bridge_tests::fire(), settlement_reach: 0, dangerous_battery: false,
        };
        enemy.resolve_battery_weapons(
            true, false, vec![(control, LauncherProjection::default())], 10,
        );
        assert!(enemy.dangerous_battery);
        assert_eq!(enemy.settlement_reach, 8);
    }

}
