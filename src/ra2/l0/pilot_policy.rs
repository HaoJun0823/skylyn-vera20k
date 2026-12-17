//! Capability-selected unit pilots and observed attack-progress bookkeeping
//! migrated from Legacy `assist/pilots.rs`. No type-name table, target choice,
//! or command emission lives here.

use std::collections::{BTreeMap, BTreeSet};

pub type Cell = (u16, u16);

pub const NO_PROGRESS_FRAMES: u64 = 900;
pub const ATTACK_RETRY_FRAMES: u64 = 450;
pub const MAX_SAMPLE_GAP: u64 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pilot {
    Crush,
    Gunner,
    Transport,
    Capture,
    Infiltrate,
    Garrison,
    Deploy,
    Repair,
    Parasite,
    Subdue,
    Harvest,
    Engage,
    Kite,
    Structure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preference {
    Any,
    Armour,
    Air,
}

impl Pilot {
    pub const fn preference(self) -> Preference {
        match self {
            Self::Parasite | Self::Subdue => Preference::Armour,
            Self::Gunner => Preference::Air,
            _ => Preference::Any,
        }
    }
}

/// Effective capability tags interpreted from the active rules. The caller
/// must resolve tag aliases and native object-category semantics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PilotCapabilities {
    pub building: bool,
    pub harvester: bool,
    pub mind_control: bool,
    pub infiltrator: bool,
    pub spy: bool,
    pub engineer: bool,
    pub gunner: bool,
    pub transport: bool,
    pub parasite: bool,
    pub deployer: bool,
    pub deploy_fire: bool,
    pub crusher: bool,
    pub armed: bool,
    pub occupier: bool,
}

/// Specialist capability precedence is the policy. An armed occupier remains
/// an ordinary fighter; garrison is its tactic rather than its entire pilot.
pub const fn pilot_for(c: PilotCapabilities) -> Pilot {
    if c.building { return Pilot::Structure; }
    if c.harvester { return Pilot::Harvest; }
    if c.mind_control { return Pilot::Subdue; }
    if c.infiltrator && c.spy { return Pilot::Infiltrate; }
    if c.engineer || c.infiltrator { return Pilot::Capture; }
    if c.gunner { return Pilot::Gunner; }
    if c.transport { return Pilot::Transport; }
    if c.parasite { return Pilot::Parasite; }
    if c.deployer && c.deploy_fire { return Pilot::Deploy; }
    if c.crusher { return Pilot::Crush; }
    if c.armed { return Pilot::Engage; }
    if c.occupier { return Pilot::Garrison; }
    Pilot::Structure
}

fn cell_distance(a: Cell, b: Cell) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AttackSample {
    target: u64,
    last_cell: Cell,
    progress_cell: Cell,
    best: i32,
    progress: u64,
    sampled: u64,
    rearm: Option<i32>,
    ammo: Option<i32>,
}

/// Observed native attack execution. Each owner decides what to do after a
/// stall; this book neither cancels nor emits an order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AttackWatch {
    active: BTreeMap<u64, AttackSample>,
    retry: BTreeMap<(u64, u64), u64>,
}

impl AttackWatch {
    pub fn allowed(&self, actor: u64, target: u64, now: u64) -> bool {
        self.retry.get(&(actor, target)).is_none_or(|end| now >= *end)
    }

    pub fn retain(&mut self, eligible: &BTreeSet<u64>, now: u64) {
        self.active.retain(|actor, _| eligible.contains(actor));
        self.retry.retain(|(actor, _), end| eligible.contains(actor) && now < *end);
    }

    pub fn tracked_attacks(&self) -> usize { self.active.len() }

    pub fn retry_holds(&self) -> usize { self.retry.len() }

    /// Return the stalled target after 900 continuously observed frames.
    /// Actual approach motion, improved distance, rearm growth, or finite-ammo
    /// consumption resets progress. Target churn by itself does not.
    pub fn sample(
        &mut self,
        now: u64,
        actor: u64,
        cell: Cell,
        target: Option<(u64, Cell)>,
        rearm: Option<i32>,
        ammo: Option<i32>,
    ) -> Option<u64> {
        let Some((target, target_cell)) = target else {
            self.active.remove(&actor);
            return None;
        };
        let distance = cell_distance(cell, target_cell);
        let mut next = AttackSample {
            target,
            last_cell: cell,
            progress_cell: cell,
            best: distance,
            progress: now,
            sampled: now,
            rearm,
            ammo,
        };
        if let Some(old) = self.active.get(&actor).copied()
            .filter(|old| now.saturating_sub(old.sampled) <= MAX_SAMPLE_GAP)
        {
            next.progress = old.progress;
            next.progress_cell = old.progress_cell;
            let same = old.target == target;
            if same { next.best = old.best.min(distance); }
            let travel = cell != old.last_cell
                && distance < cell_distance(old.last_cell, target_cell)
                && ((same && distance < old.best)
                    || cell_distance(cell, old.progress_cell) >= 3);
            let fire = same && (rearm.zip(old.rearm).is_some_and(|(new, old)| new > old)
                || ammo.zip(old.ammo).is_some_and(|(new, old)|
                    new >= 0 && old >= 0 && new < old));
            if travel || fire {
                next.progress = now;
                next.progress_cell = cell;
            }
        }
        self.active.insert(actor, next);
        if now.saturating_sub(next.progress) >= NO_PROGRESS_FRAMES
            && self.allowed(actor, target, now)
        {
            self.retry.insert((actor, target), now.saturating_add(ATTACK_RETRY_FRAMES));
            self.active.remove(&actor);
            Some(target)
        } else {
            None
        }
    }
}
