//! Rule-grounded assault forecast from legacy assist/advance/assault.rs.
//! A forecast evaluates exactly the named, local cohort. It is advice, not
//! permission to acquire a member, replace a task, or submit an Attack.
use crate::core::{ActorId, Domain, Fact, Tick};
use crate::ra2::{combat::CombatFrame, mining, transport, world::World};
use super::site_risk::{Cell, cell_distance};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_LEADER_PROBES: usize = 48;
pub const MAX_MEMBERS: usize = 512;
pub const MAX_THREATS: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssaultMode { Normal, DecisiveBattery, DecisiveController }
impl AssaultMode {
    pub fn minimum(self, continuing: bool) -> usize {
        match (self, continuing) {
            (Self::Normal, false) => 3,
            (Self::Normal, true) => 2,
            (_, false) => 8,
            (_, true) => 4,
        }
    }
    fn maximum_frames(self) -> u64 {
        match self {
            Self::Normal => 540,
            Self::DecisiveBattery => 420,
            Self::DecisiveController => 180,
        }
    }
}

/// Geometric search evaluates the actual local prefix, including the full
/// cohort, rather than imposing the leader-probe bound on available fighters.
pub fn cohort_prefixes(n: usize, mode: AssaultMode) -> Vec<usize> {
    if n > MAX_MEMBERS { return Vec::new(); }
    let mut size = mode.minimum(false);
    let mut result = Vec::new();
    while size <= n {
        result.push(size);
        if size == n { break; }
        size = size.saturating_mul(2).min(n);
    }
    result
}

/// Input order is proximity to target then lifetime identity. Stable ties
/// choose the earlier candidate, as in the legacy local-density search.
pub fn cohesive_leader(cells: &[Cell]) -> Option<Cell> {
    if cells.len() > MAX_MEMBERS { return None; }
    cells.iter().take(MAX_LEADER_PROBES).copied().enumerate()
        .max_by_key(|(index, at)| (
            cells.iter().filter(|p| cell_distance(**p, *at) <= 8).count(),
            std::cmp::Reverse(*index),
        )).map(|(_, at)| at)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectFire {
    /// Thousandths of HP per 90 frames, from the resolved native weapon.
    pub output90_milli: u64,
    pub volley_milli: u64,
    pub range_cells: u16,
    pub splash: bool,
}
impl DirectFire {
    /// Convert the existing L0 native weapon-model output. Splash is an
    /// additional observed warhead fact; unmodeled weapons cannot enter.
    pub fn from_match(value: super::combat::WeaponMatch, splash: &Fact<bool>) -> Option<Self> {
        let super::combat::WeaponMatch::Direct(fire) = value else { return None; };
        let converted = Self {
            output90_milli: fire.output90_milli, volley_milli: fire.volley_milli,
            range_cells: u16::try_from(fire.range_cells()).ok()?, splash: *splash.known()?,
        };
        converted.valid().then_some(converted)
    }
    fn output(self) -> u128 { u128::from((self.output90_milli / 90).max(1)) }
    fn opening(self) -> u128 { u128::from(self.volley_milli).div_ceil(1000) }
    fn valid(self) -> bool {
        self.output90_milli > 0 && self.volley_milli > 0 && self.range_cells > 0
            && self.output90_milli <= u64::from(u32::MAX)
            && self.volley_milli <= u64::from(u32::MAX)
    }
}

/// Host facts for one exact lifetime identity. eligibility includes ground
/// combat category, health floor, native order admission, available movement,
/// service/ammo state, and all mode-specific checks from legacy eligible().
/// False or unknown never becomes a usable attacker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub actor: ActorId,
    pub eligible: Fact<bool>,
    pub hp: u32,
    pub replacement_cost: u32,
    pub speed_percent: u32,
    pub route_reachable: Fact<bool>,
    pub fire: Fact<DirectFire>,
    pub control_immune: Fact<bool>,
    pub controller_secondary_safe: Fact<bool>,
}

/// One current visible hostile source's pairwise response to a member.
/// Outside must be positively established (no effective threat intersects
/// the considered approach); missing rows and unmodeled effects are unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Outside,
    Direct { fire: DirectFire, opening_can_hit: bool },
    Control,
    Unresolved,
    SelectedController,
}
#[derive(Clone, Debug)]
pub struct ThreatSource {
    pub actor: ActorId,
    pub replies: BTreeMap<ActorId, Reply>,
}
#[derive(Clone, Debug)]
pub struct AssaultProjection {
    pub observed_at: Tick,
    pub target: ActorId,
    /// Visible, damageable, ground target of the appropriate kind.
    pub target_eligible: Fact<bool>,
    pub target_cost: u32,
    /// Positive completeness for the legal current visible threat projection
    /// (not a claim that fog is empty). The caller must not silently truncate.
    pub threat_projection_complete: Fact<bool>,
    pub single_controller_rof: Fact<u32>,
    pub members: Vec<Member>,
    pub sources: Vec<ThreatSource>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForecastError {
    Stale, MissingEvidence, Ineligible, InvalidProjection, BudgetExceeded,
    NotCohesive, ControlRisk, LethalOpening, TooSlow,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forecast {
    pub hp: u64,
    pub target_hp: u32,
    pub frames: u64,
    pub approach: u64,
    pub loss_hp: u64,
    pub loss_credits: u64,
    pub allowed: bool,
}

fn cell(xy: (i32, i32)) -> Option<Cell> {
    Some((u16::try_from(xy.0).ok()?, u16::try_from(xy.1).ok()?))
}
fn known_true(value: &Fact<bool>) -> Result<(), ForecastError> {
    match value {
        Fact::Known(true) => Ok(()),
        Fact::Known(false) => Err(ForecastError::Ineligible),
        _ => Err(ForecastError::MissingEvidence),
    }
}
fn approach_frames(distance: i32, reach: u16, speed: u32) -> u64 {
    let gap = (distance - (i32::from(reach) - 1).max(1)).max(0) as u64;
    gap * 150 / u64::from(speed.max(1)) + 20
}
fn narrow(value: u128) -> u64 { value.min(u128::from(u64::MAX)) as u64 }

/// Evaluate current World/CombatFrame and the corresponding rule projection.
/// The caller must still ask L2 for actual membership and L4 for execution.
/// Individual compatibility and current authority are rechecked here;
/// a previously accepted forecast cannot be used as a command receipt.
pub fn forecast(
    world: &World, projection: &AssaultProjection, mode: AssaultMode,
    continuing: bool,
) -> Result<Forecast, ForecastError> {
    use ForecastError::*;
    if projection.observed_at != world.tick { return Err(Stale); }
    let frame = CombatFrame::current(world).ok_or(MissingEvidence)?;
    let n = projection.members.len();
    if n > MAX_MEMBERS || projection.sources.len() > MAX_THREATS { return Err(BudgetExceeded); }
    if n < mode.minimum(continuing) { return Err(Ineligible); }
    known_true(&projection.target_eligible)?;
    if projection.threat_projection_complete.known() != Some(&true) { return Err(MissingEvidence); }
    let target = projection.target;
    let Some(crate::ra2::combat::TargetPresence::Hostile { xy, health }) =
        frame.targets.get(&target) else { return Err(MissingEvidence); };
    let at = cell(*xy).ok_or(InvalidProjection)?;
    let target_hp = u32::try_from(*health.known().ok_or(MissingEvidence)?)
        .ok().filter(|hp| *hp > 0).ok_or(InvalidProjection)?;
    let controller_rof = if mode == AssaultMode::DecisiveController {
        Some(*projection.single_controller_rof.known().filter(|n| **n > 0).ok_or(MissingEvidence)?)
    } else { None };

    let mut ids = BTreeSet::new();
    let mut cells = Vec::with_capacity(n);
    let (mut hp, mut cost, mut output, mut travel) = (0u128, 0u128, 0u128, 0u64);
    let (mut susceptible_hp, mut susceptible_output) = (0u128, 0u128);
    for member in &projection.members {
        let actor = member.actor;
        if !ids.insert(actor) || actor == target || actor.session != target.session {
            return Err(InvalidProjection);
        }
        known_true(&member.eligible)?;
        if !world.authority.permits(actor, Domain::Forces)
            || mining::service_blocked(world, actor) || transport::service_blocked(world, actor) {
            return Err(Ineligible);
        }
        let unit = world.actors.get(&actor).ok_or(MissingEvidence)?;
        unit.position.known().ok_or(MissingEvidence)?;
        let modes = unit.movement.known().ok_or(MissingEvidence)?;
        if !modes.contains(&crate::ra2::world::Mode::Native) { return Err(Ineligible); }
        let origin = cell(unit.xy.ok_or(MissingEvidence)?).ok_or(InvalidProjection)?;
        cells.push((actor, origin));
        let contact = frame.contact(actor, target).ok_or(MissingEvidence)?;
        known_true(&contact.compatible)?;
        let ready = *contact.in_range.known().ok_or(MissingEvidence)?;
        let fire = *member.fire.known().ok_or(MissingEvidence)?;
        if !fire.valid() || member.hp == 0 || member.speed_percent == 0 {
            return Err(InvalidProjection);
        }
        let distance = cell_distance(origin, at);
        if !ready {
            known_true(&member.route_reachable)?;
            if mode != AssaultMode::Normal && distance > i32::from(fire.range_cells) + 10 {
                return Err(Ineligible);
            }
        }
        hp += u128::from(member.hp);
        cost += u128::from(member.replacement_cost.max(1));
        output += fire.output();
        travel = travel.max(if ready { 20 } else {
            approach_frames(distance, fire.range_cells, member.speed_percent)
        });
        if controller_rof.is_some() {
            known_true(&member.controller_secondary_safe)?;
            if !*member.control_immune.known().ok_or(MissingEvidence)? {
                susceptible_hp = susceptible_hp.max(u128::from(member.hp));
                susceptible_output = susceptible_output.max(fire.output());
            }
        }
    }
    cells.sort_by_key(|(id, p)| (cell_distance(*p, at), *id));
    let positions: Vec<_> = cells.iter().map(|(_, at)| *at).collect();
    let leader = cohesive_leader(&positions).ok_or(NotCohesive)?;
    if positions.iter().any(|p| cell_distance(*p, leader) > 8) { return Err(NotCohesive); }

    // 65% nominal friendly output, losing the strongest susceptible gun to
    // the one budgeted immediate capture. No unobserved reinforcements.
    let effective = ((output - susceptible_output) * 65 / 100).max(1);
    let frames = narrow(u128::from(travel) + (u128::from(target_hp) * 1000).div_ceil(effective) + 30);
    if frames > 540 { return Err(TooSlow); }
    if controller_rof.is_some_and(|rof| susceptible_hp > 0 && frames >= u64::from(rof)) {
        return Err(ControlRisk);
    }
    let mut seen = BTreeSet::new();
    let (mut incoming, mut opening, mut threats) = (0u128, 0u128, 0usize);
    for source in &projection.sources {
        if !seen.insert(source.actor) || source.actor.session != target.session
            || frame.hostile_xy(source.actor).is_none()
            || source.replies.len() != n {
            return Err(InvalidProjection);
        }
        let selected = controller_rof.is_some() && source.actor == target;
        let (mut worst, mut volley) = (0u128, 0u128);
        for member in &projection.members {
            let reply = source.replies.get(&member.actor).ok_or(MissingEvidence)?;
            if selected {
                if *reply != Reply::SelectedController { return Err(InvalidProjection); }
                continue;
            }
            match *reply {
                Reply::Outside => {}
                Reply::Control => return Err(ControlRisk),
                Reply::Unresolved => return Err(MissingEvidence),
                Reply::SelectedController => return Err(InvalidProjection),
                Reply::Direct { fire, opening_can_hit } => {
                    if !fire.valid() { return Err(InvalidProjection); }
                    let splash = if fire.splash { 175 } else { 100 };
                    let shot = fire.opening() * splash / 100;
                    if opening_can_hit && shot >= u128::from(member.hp) { return Err(LethalOpening); }
                    worst = worst.max(fire.output() * splash / 100);
                    volley = volley.max(shot);
                }
            }
        }
        if worst > 0 { threats += 1; incoming += worst; opening += volley; }
    }
    // Even a source with zero effective output must be explicitly projected
    // for the target. A missing selected controller cannot be budgeted away.
    if !seen.contains(&target) || frame.targets.iter().any(|(id, fact)|
        matches!(fact, crate::ra2::combat::TargetPresence::Hostile { .. })
            && !seen.contains(id)) { return Err(MissingEvidence); }
    let loss = (incoming * u128::from(frames) / 1000 + opening)
        * (if threats > 1 { 125 } else { 100 }) / 100 + susceptible_hp * 3 / 2;
    let loss_credits = loss * cost / hp;
    let allowed = frames <= mode.maximum_frames()
        && loss * 100 <= hp * (if mode == AssaultMode::Normal { 30 } else { 35 })
        && (mode != AssaultMode::Normal
            || loss_credits <= u128::from(projection.target_cost.max(1)) * 3 / 2 + cost / 10);
    Ok(Forecast { hp: narrow(hp), target_hp, frames, approach: travel,
        loss_hp: narrow(loss), loss_credits: narrow(loss_credits), allowed })
}
