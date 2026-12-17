//! Ordinary advance and target ranking from assist/advance/{ordinary,targets}.rs.
//! Projected, current legal facts only. L0 offers candidates; L1 names the
//! objective and L2 owns actual task assignments.
use crate::core::{ActorId, Domain, Fact, Tick};
use crate::ra2::{combat::CombatFrame, world::{Mode, World}};
use super::site_risk::{Cell, cell_distance};
use std::collections::{BTreeMap, BTreeSet};

pub const FRONT_SEPARATION: i32 = 18;
pub const ASSEMBLY_RADIUS: i32 = 10;
pub const STALL: Tick = 900;
pub const RETRY: Tick = 900;
pub const MAX_TARGETS: usize = 2048;
pub const MAX_ACTORS: usize = 512;
pub const MAX_PAIRS: usize = 32768;
const TARGET_WINDOW: usize = 12;

#[derive(Clone, Debug)]
pub struct OrdinaryUnit {
    /// Conventional mobile combatant, available, not hand-owned or specialist.
    pub eligible: Fact<bool>,
    pub points: Fact<u32>,
}
#[derive(Clone, Debug)]
pub struct OrdinaryTarget {
    /// Operational long-range/control batteries belong to specialist plans.
    pub ordinary: Fact<bool>,
    pub invulnerable: Fact<bool>,
    pub protected_prize: Fact<bool>,
    pub liberation_target: Fact<bool>,
    pub refinery: Fact<bool>,
    pub home_threat: Fact<bool>,
    /// Observed local enemy combat points within the actual 18-cell region.
    pub enemy_points: Fact<u32>,
}
#[derive(Clone, Debug)]
pub struct OrdinaryPair {
    /// Native can_contribute_attack, can_engage and current ammo admission.
    pub native_admitted: Fact<bool>,
    /// Actor-specific native route and effective control/fire leg review.
    pub approach_safe: Fact<bool>,
    pub stationary_safe: Fact<bool>,
    /// Current direct trade is acceptable, including actual local support.
    pub trade_acceptable: Fact<bool>,
}
#[derive(Clone, Debug)]
pub struct OrdinaryFrame {
    pub observed_at: Tick,
    pub offensive_allowed: Fact<bool>,
    pub core_at_risk: Fact<bool>,
    pub actors: BTreeMap<ActorId, OrdinaryUnit>,
    pub targets: BTreeMap<ActorId, OrdinaryTarget>,
    pub pairs: BTreeMap<(ActorId, ActorId), OrdinaryPair>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewError { Stale, WorkLimit, Unknown, Ineligible, Understrength }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub actor: ActorId,
    pub cell: Cell,
    pub points: u32,
    pub ready: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontAdvice {
    pub target: ActorId,
    pub target_cell: Cell,
    pub rally: Cell,
    pub required_points: u64,
    pub local_points: u64,
    pub members: Vec<ActorId>,
    pub minimum: usize,
}

fn yes(f: &Fact<bool>) -> bool { f.known() == Some(&true) }
fn no(f: &Fact<bool>) -> bool { f.known() == Some(&false) }
fn xy_cell(xy: (i32, i32)) -> Option<Cell> {
    Some((u16::try_from(xy.0).ok()?, u16::try_from(xy.1).ok()?))
}

pub fn required_points(enemy_points: u32) -> u64 {
    (u64::from(enemy_points) * 1200).div_ceil(1000)
}
pub fn sufficient(points: u64, count: usize, required: u64, minimum: usize) -> bool {
    points > 0 && points >= required && count >= minimum && minimum > 0
}
pub fn local_objective_rank(distance: i32, refinery: bool) -> i32 {
    distance.saturating_sub(if refinery { 4 } else { 0 })
}
pub fn regional_objective_rank(home: Option<Cell>, from: Cell, at: Cell,
    refinery: bool) -> (i32, i32, i32) {
    let depth = home.map_or(0, |h| cell_distance(h, at));
    (depth / 12, local_objective_rank(cell_distance(from, at), refinery), depth)
}
pub fn perimeter_rank(distance: i32, battery: bool, strategic: bool) -> Option<(u8, i32)> {
    if distance < 0 { None }
    else if battery && distance <= 36 { Some((0, distance)) }
    else if strategic && distance <= 28 { Some((1, distance)) }
    else { None }
}
pub fn power_target_rank(distance: i32, output: i32) -> i32 {
    distance.saturating_sub((output.max(0) / 100).min(9))
}

pub fn current(world: &World) -> Result<&OrdinaryFrame, ReviewError> {
    let frame = world.ordinary.as_ref().filter(|f| f.observed_at == world.tick)
        .ok_or(ReviewError::Stale)?;
    if frame.actors.len() > MAX_ACTORS || frame.targets.len() > MAX_TARGETS
        || frame.pairs.len() > MAX_PAIRS { return Err(ReviewError::WorkLimit); }
    if CombatFrame::current(world).is_none() { return Err(ReviewError::Stale); }
    Ok(frame)
}
fn target_info(world: &World, frame: &OrdinaryFrame, target: ActorId)
    -> Result<(Cell, u64), ReviewError> {
    let t = frame.targets.get(&target).ok_or(ReviewError::Unknown)?;
    let at = CombatFrame::current(world).and_then(|f| f.hostile_xy(target))
        .and_then(xy_cell).ok_or(ReviewError::Unknown)?;
    if [&t.ordinary, &t.invulnerable, &t.protected_prize, &t.liberation_target]
        .iter().any(|f| f.known().is_none()) { return Err(ReviewError::Unknown); }
    if !yes(&t.ordinary) || !no(&t.invulnerable) || !no(&t.protected_prize)
        || !no(&t.liberation_target) { return Err(ReviewError::Ineligible); }
    if !yes(&frame.offensive_allowed) && !yes(&t.home_threat) {
        return Err(ReviewError::Ineligible);
    }
    Ok((at, required_points(*t.enemy_points.known().ok_or(ReviewError::Unknown)?)))
}

fn candidate(world: &World, frame: &OrdinaryFrame, actor: ActorId, target: ActorId,
    target_cell: Cell, continuing: bool) -> Option<Candidate> {
    if actor == target || actor.session != target.session
        || !world.authority.permits(actor, Domain::Forces)
        || crate::ra2::mining::service_blocked(world, actor)
        || crate::ra2::transport::service_blocked(world, actor) { return None; }
    let unit = world.actors.get(&actor)?;
    unit.position.known()?;
    if !unit.movement.known()?.contains(&Mode::Native) { return None; }
    let cell = xy_cell(unit.xy?)?;
    let profile = frame.actors.get(&actor)?;
    if !yes(&profile.eligible) { return None; }
    let points = *profile.points.known()?;
    if points == 0 { return None; }
    let pair = frame.pairs.get(&(actor, target))?;
    let combat = CombatFrame::current(world)?;
    let contact = combat.contact(actor, target)?;
    if !yes(&contact.compatible) || !yes(&pair.native_admitted) || !yes(&pair.trade_acceptable)
        ||crate::ra2::micro::permits_attack(world,actor,target,false,false).is_err(){
        return None;
    }
    let ready = *contact.in_range.known()?;
    if (ready && !yes(&pair.stationary_safe)) || (!ready && !yes(&pair.approach_safe)) { return None; }
    let target_facts = frame.targets.get(&target)?;
    let home = yes(&target_facts.home_threat);
    if !yes(&frame.offensive_allowed) && (!home || cell_distance(cell, target_cell) > 24) {
        return None;
    }
    // During a core emergency, only local defence or an already established
    // engagement / ready shot avoids a new remote commitment.
    if !no(&frame.core_at_risk) && !home && !ready {
        let engaged = combat.actors.get(&actor)
            .is_some_and(|a| a.native_target.known() == Some(&Some(target)));
        if !continuing || !engaged { return None; }
    }
    Some(Candidate { actor, cell, points, ready })
}

/// Visible objective suggestions in regional order. A rotating tail prevents
/// unreachable nearby targets monopolizing all probes. No fallback to an
/// unreachable or merely remembered entity.
pub fn ranked_targets(world: &World, home: Option<Cell>, from: Cell,
    population: &BTreeSet<ActorId>) -> Result<Vec<ActorId>, ReviewError> {
    let frame = current(world)?;
    if population.len() > MAX_ACTORS { return Err(ReviewError::WorkLimit); }
    let mut sorted: Vec<_> = frame.targets.iter().filter_map(|(&id, target)| {
        let (at, _) = target_info(world, frame, id).ok()?;
        let refinery = *target.refinery.known()?;
        Some((regional_objective_rank(home, from, at, refinery), id, at))
    }).collect();
    sorted.sort_unstable();
    let head = sorted.len().min(TARGET_WINDOW);
    let tail = &sorted[head..];
    let offset = (world.tick / 120) as usize % tail.len().max(1);
    Ok(sorted[..head].iter().chain(tail.iter().cycle().skip(offset)
        .take(tail.len().min(TARGET_WINDOW)))
        .filter(|(_, id, at)| population.iter().any(|&actor|
            candidate(world, frame, actor, *id, *at, false).is_some()))
        .map(|(_, id, _)| *id).collect())
}

/// A single explicit target: choose a physically assembled cohort near the
/// supplied rally, with the legacy extra 20% allocation margin. Unassembled
/// remote strength is not authorization to launch.
pub fn assembled_front(world: &World, target: ActorId, rally: Cell,
    population: &BTreeSet<ActorId>, minimum: usize) -> Result<FrontAdvice, ReviewError> {
    let frame = current(world)?;
    if population.len() > MAX_ACTORS { return Err(ReviewError::WorkLimit); }
    if minimum == 0 || minimum > population.len() { return Err(ReviewError::Understrength); }
    let (target_cell, required) = target_info(world, frame, target)?;
    let mut pool: Vec<_> = population.iter().filter_map(|&actor|
        candidate(world, frame, actor, target, target_cell, false))
        .filter(|u| cell_distance(u.cell, rally) <= ASSEMBLY_RADIUS).collect();
    pool.sort_by_key(|u| (!u.ready, cell_distance(u.cell, target_cell), u.actor));
    let goal = required.saturating_add(required / 5);
    let mut members = Vec::new();
    let mut local_points = 0u64;
    for u in pool {
        if sufficient(local_points, members.len(), goal, minimum) { break; }
        members.push(u.actor);
        local_points += u64::from(u.points);
    }
    if !sufficient(local_points, members.len(), required, minimum) {
        return Err(ReviewError::Understrength);
    }
    Ok(FrontAdvice { target, target_cell, rally, required_points: required,
        local_points, members, minimum })
}

/// Recheck the actually still-leased members. Do not count an outsider or
/// replace a missing member. Individual safety is rechecked even when the
/// remaining cohort is sufficient. This permits only new proposals, not a
/// native stop or guaranteed recall of already accepted commands.
pub fn review_front(world: &World, target: ActorId, minimum: usize,
    live_members: &BTreeSet<ActorId>) -> Result<BTreeSet<ActorId>, ReviewError> {
    let frame = current(world)?;
    if live_members.len() > MAX_ACTORS { return Err(ReviewError::WorkLimit); }
    let (at, required) = target_info(world, frame, target)?;
    let mut admitted = BTreeSet::new();
    let mut points = 0u64;
    for &actor in live_members {
        if let Some(u) = candidate(world, frame, actor, target, at, true) {
            admitted.insert(actor);
            points += u64::from(u.points);
        }
    }
    if !sufficient(points, admitted.len(), required, minimum) {
        return Err(ReviewError::Understrength);
    }
    Ok(admitted)
}

/// Current shortfall of an already existing ordinary front. Count only
/// actually admitted current members, even when the cohort is understrength.
pub fn reinforcement_need(w:&World,target:ActorId,minimum:usize,live:&BTreeSet<ActorId>)
    ->Option<(u64,u64,usize)>{
    let f=current(w).ok()?;
    if live.is_empty()||live.len()>MAX_ACTORS||minimum==0
        ||!yes(&f.offensive_allowed)||!no(&f.core_at_risk){return None;}
    let (at,required)=target_info(w,f,target).ok()?;
    // A missing/ambiguous member projection is not evidence of a shortfall.
    // Require a current positive candidate for every still-authorized member.
    let members:Vec<_>=live.iter().map(|&a|candidate(w,f,a,target,at,true)).collect::<Option<_>>()?;
    let points=members.iter().map(|a|u64::from(a.points)).sum();
    (points<required||members.len()<minimum).then_some((required,points,members.len()))
}
pub fn reinforcement_candidate(w:&World,actor:ActorId,target:ActorId)->bool{
    current(w).ok().is_some_and(|f|yes(&f.offensive_allowed)&&no(&f.core_at_risk)
        &&target_info(w,f,target).ok().is_some_and(|(xy,_)|candidate(w,f,actor,target,xy,false).is_some()))
}

/// Legacy unstarted assignment watchdog. The progress clock follows the
/// actor across new candidate targets, not strategic replanning itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unstarted {
    pub actor: ActorId,
    pub target: ActorId,
    pub progress_at: Tick,
    sampled_at: Tick,
    last_cell: Cell,
    progress_cell: Cell,
    best_distance: i32,
    pub retargets: u16,
}
impl Unstarted {
    pub fn new(actor: ActorId, target: ActorId, cell: Cell, objective: Cell, now: Tick) -> Self {
        Self { actor, target, progress_at: now, sampled_at: now, last_cell: cell,
            progress_cell: cell, best_distance: cell_distance(cell, objective), retargets: 0 }
    }
    pub fn sample(&mut self, actor: ActorId, target: ActorId, cell: Cell, objective: Cell,
        now: Tick) -> bool {
        if actor != self.actor || target.session != actor.session || now <= self.sampled_at { return false; }
        let d = cell_distance(cell, objective);
        let moved_toward = cell != self.last_cell && d < cell_distance(self.last_cell, objective);
        let changed = self.target != target;
        let progress = moved_toward && if changed {
            cell_distance(cell, self.progress_cell) >= 3
        } else { d < self.best_distance };
        if progress { self.progress_at = now; self.progress_cell = cell; }
        if changed {
            self.target = target;
            self.best_distance = d;
            self.retargets = self.retargets.saturating_add(1);
        } else { self.best_distance = self.best_distance.min(d); }
        self.last_cell = cell;
        self.sampled_at = now;
        progress
    }
    pub fn stalled(&self, now: Tick) -> bool {
        now >= self.progress_at && now - self.progress_at >= STALL
    }
}
