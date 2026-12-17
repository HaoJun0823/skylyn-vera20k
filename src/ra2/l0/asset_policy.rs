//! Strategic capture candidates from legacy assist/asset_ops.rs.
//! Survey memory only supports reconnaissance. The actual capture task,
//! native attempt and ownership receipt belong to the existing L2/CaptureBook.
use crate::core::{ActorId, Fact, Tick};
use crate::ra2::{capture::Ownership, world::World};
use super::site_risk::{Cell, cell_distance};
use std::collections::{BTreeMap, BTreeSet};

pub const SURVEY_INTERVAL: Tick = 30;
pub const CAPTURE_SETTLE: Tick = 90;
pub const TECH_WINDOW: Tick = 3600;
pub const MAX_SITES: usize = 2048;
pub const MAX_APPROACHES: usize = 32768;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value { Public, Utility, Technology, Barracks, Factory, Yard }
impl Value {
    pub fn score(self) -> i32 {
        match self { Self::Public => 25, Self::Utility => 32, Self::Technology => 45,
            Self::Barracks => 60, Self::Factory => 80, Self::Yard => 100 }
    }
    pub fn capital(self) -> bool { self >= Self::Technology }
}
#[derive(Clone, Debug)]
pub struct Site {
    pub cell: Cell,
    pub value: Option<Value>,
    pub visible: Fact<bool>,
    pub capturable: Fact<bool>,
    pub hostile: Fact<bool>,
    pub public: Fact<bool>,
    pub foreign_yard: Fact<bool>,
    pub easy_capture: Fact<bool>,
    pub income: Fact<bool>,
    pub cash_amount: Fact<u32>,
    pub cash_delay: Fact<u32>,
    pub repair_or_hospital: Fact<bool>,
    pub health: Fact<u32>,
    pub max_health: Fact<u32>,
    pub cost: Fact<u32>,
    pub site_safe: Fact<bool>,
    pub walled: Fact<bool>,
}
#[derive(Clone, Debug)]
pub struct AssetFrame {
    pub observed_at: Tick,
    pub sites: BTreeMap<ActorId, Site>,
    /// Positive current native route/safety review of each actual engineer.
    pub approaches: BTreeMap<(ActorId, ActorId), Fact<bool>>,
    /// Positive identity retirement from complete legal footprint observation,
    /// not an absent ID, mere timeout or unknown shroud.
    pub retired: BTreeSet<ActorId>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status { Unseen, Threatened, Open, Owned, Unavailable, Unresolved }

fn yes(f: &Fact<bool>) -> bool { f.known() == Some(&true) }
fn no(f: &Fact<bool>) -> bool { f.known() == Some(&false) }

pub fn current(w: &World) -> Option<&AssetFrame> {
    w.asset_ops.as_ref().filter(|f| f.observed_at == w.tick && f.sites.len() <= MAX_SITES
        && f.approaches.len() <= MAX_APPROACHES && f.retired.len() <= MAX_SITES)
}
fn ownership(w: &World, target: ActorId) -> Option<Ownership> {
    w.capture.as_ref().filter(|f| f.observed_at == w.tick)
        .and_then(|f| f.ownership.get(&target)).copied()
}
pub fn status(w: &World, target: ActorId) -> Status {
    if ownership(w,target) == Some(Ownership::Own) { return Status::Owned; }
    if ownership(w,target) == Some(Ownership::Destroyed) { return Status::Unavailable; }
    let Some(frame) = current(w) else { return Status::Unresolved; };
    if frame.retired.contains(&target) { return Status::Unavailable; }
    let Some(s) = frame.sites.get(&target) else { return Status::Unseen; };
    if !yes(&s.visible) { return Status::Unseen; }
    if no(&s.capturable) { return Status::Unavailable; }
    if !yes(&s.capturable) || s.hostile.known().is_none() { return Status::Unresolved; }
    if no(&s.site_safe) || yes(&s.walled) { return Status::Threatened; }
    if yes(&s.site_safe) && no(&s.walled) { Status::Open } else { Status::Unresolved }
}

pub fn security_priority(value: Value, income: bool, distance_sq: u32, local: usize,
    joint: bool) -> Option<i32> {
    if value >= Value::Factory || (income && distance_sq <= 28*28)
        || (value >= Value::Technology && distance_sq <= 28*28)
        || distance_sq <= 20*20 || (joint && local >= 3) {
        Some(value.score() + if income { 35 } else { 0 })
    } else { None }
}
pub fn coalition_candidate(status: Status, hostile: bool, value: Value, local: usize) -> bool {
    status == Status::Threatened || (status == Status::Open && hostile && value.capital() && local >= 3)
}
pub fn muster_capacity(defenders: usize) -> usize { defenders.saturating_sub(3).min(2) }
pub fn retry_delay(failures: u8) -> Tick { 360 * u64::from(failures.clamp(1, 4)) }

pub fn travel_penalty(value: Option<Value>, distance: i32) -> i32 {
    let (near, far) = match value { Some(Value::Yard) => (110i32, 45i32),
        Some(Value::Factory) => (115, 60), _ => (120, 120) };
    let d = distance.max(0);
    d.min(40).saturating_mul(near).saturating_add(d.saturating_sub(40).max(0).saturating_mul(far))
}

/// Score only currently visible rule-resolved asset facts. Unknown values are
/// not substituted with zero; a partial profile remains unresolved.
pub fn capture_priority(w: &World, target: ActorId, from: Cell, short_income: bool) -> Option<i32> {
    let frame = current(w)?;
    if !matches!(status(w,target), Status::Open | Status::Threatened) { return None; }
    let s = frame.sites.get(&target)?;
    let hostile = *s.hostile.known()?;
    let public = *s.public.known()?;
    let foreign = *s.foreign_yard.known()?;
    let easy = *s.easy_capture.known()?;
    let income = *s.income.known()?;
    let repair = *s.repair_or_hospital.known()?;
    let amount = *s.cash_amount.known()?;
    let delay = (*s.cash_delay.known()?).max(1);
    let max_hp = *s.max_health.known()?;
    let hp = *s.health.known()?;
    if hp == 0 || max_hp == 0 || hp > max_hp { return None; }
    let cost = *s.cost.known()?;
    let recurring = (u64::from(amount) * 900 / u64::from(delay)).min(6000) as i32;
    let capital = (u64::from(cost) * u64::from(hp) / u64::from(max_hp)).min(4000) as i32;
    Some(s.value.map_or(10, Value::score) * 100 + capital
        + if hostile && easy {1800} else {0}
        + if foreign {3500} else {0}
        + if public {4500} else {0}
        + if income && short_income {4000} else {0}
        + if recurring > 0 {3000 + recurring.min(4000)} else {0}
        + if repair {1500} else {0}
        + if !hostile {1800} else {0}
        - travel_penalty(s.value, cell_distance(from, s.cell)))
}

/// Existing capture implementation supports positively hostile, currently
/// capturable targets. Nonhostile public structures may be ranked but not
/// passed to a native Capture until that ownership capability is supported.
pub fn admitted(w: &World, actor: ActorId, target: ActorId) -> bool {
    status(w,target) == Status::Open
        && ownership(w,target) == Some(Ownership::Hostile)
        && crate::ra2::capture::eligible(w,actor,target)
        && current(w).and_then(|f| f.approaches.get(&(actor,target))).is_some_and(yes)
}

#[derive(Clone, Copy, Debug)]
struct Sighting { cell: Cell, value: Value, hostile: bool, last_seen: Tick }
#[derive(Default)]
pub struct AssetMemory {
    session: Option<u64>,
    last: Option<Tick>,
    sites: BTreeMap<ActorId, Sighting>,
}
impl AssetMemory {
    /// Caller names the observation subject's session. A rewind or identity
    /// change clears memory. New facts are visible contacts, never fog reads.
    pub fn observe(&mut self, w: &World, session: u64) {
        if self.session != Some(session) || self.last.is_some_and(|at| w.tick < at) {
            *self = Self { session: Some(session), ..Self::default() };
        }
        let Some(f) = current(w) else { return; };
        self.last = Some(w.tick);
        self.sites.retain(|id,s| id.session == session && !f.retired.contains(id)
            && !matches!(ownership(w,*id), Some(Ownership::Own | Ownership::Destroyed))
            && w.tick.saturating_sub(s.last_seen) < TECH_WINDOW);
        for (&id, site) in &f.sites {
            if id.session != session || !yes(&site.visible) || f.retired.contains(&id)
                || matches!(ownership(w,id), Some(Ownership::Own | Ownership::Destroyed)) { continue; }
            if no(&site.capturable) { self.sites.remove(&id); continue; }
            if !yes(&site.capturable) { continue; }
            let (Some(value), Some(&hostile)) = (site.value, site.hostile.known()) else { continue; };
            if self.sites.len() >= MAX_SITES && !self.sites.contains_key(&id) { continue; }
            self.sites.insert(id, Sighting { cell: site.cell, value, hostile, last_seen: w.tick });
        }
    }
    /// Only cells for revisiting, no attackable entity IDs or current ownership
    /// claims. Already visible entries are not re-scouted within this cadence.
    pub fn recon_cells(&self, now: Tick) -> Vec<Cell> {
        let mut ranked: Vec<_> = self.sites.values().filter(|s|
            now >= s.last_seen && (SURVEY_INTERVAL..TECH_WINDOW).contains(&(now - s.last_seen))
                && (!s.hostile || s.value >= Value::Factory || s.value == Value::Public))
            .map(|s| (std::cmp::Reverse(s.value), s.cell)).collect();
        ranked.sort_unstable();
        let mut seen = BTreeSet::new();
        ranked.into_iter().map(|(_, at)| at).filter(|at| seen.insert(*at)).collect()
    }
}
