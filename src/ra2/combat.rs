//! Current, legal RA2 combat observations. No inferred disappearance is a kill.
use crate::core::{ActorId, Fact, TaskId, Tick};
use super::{l0::tactical::{Shell, Threat}, world::{CellKey, World}};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk { Cautious, Advance }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetPresence {
    Hostile { xy: (i32,i32), health: Fact<i32> },
    /// Positive host evidence of destruction of this exact lifetime identity.
    Destroyed,
    /// Positively observed to have changed allegiance; not a kill.
    NonHostile,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FireContact {
    /// Actual currently understood weapon/target compatibility, not type labels.
    pub compatible: Fact<bool>,
    pub in_range: Fact<bool>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombatPost {
    pub cell: CellKey,
    /// Verified estimated time along the native reachable route.
    pub travel_ticks: u32,
}
#[derive(Clone, Debug)]
pub struct CombatActor {
    pub hold_supported: Fact<bool>,
    /// Current interpreted suitability for protective escort, including actual
    /// weapon, mobility and native orderability. Unknown is not eligible.
    pub escort_supported: Fact<bool>,
    pub contacts: BTreeMap<ActorId, FireContact>,
    pub native_target: Fact<Option<ActorId>>,
    pub weapon_identity: Fact<i64>,
    pub rearm: Fact<u32>,
    pub ammo: Fact<u32>,
    /// Per-actor threat interpretation, not the union of other actors' guns.
    pub threats: Vec<Threat>,
    pub shells: Vec<Shell>,
    pub posts: BTreeMap<(u16,u16),CombatPost>,
    pub extent: (u16,u16),
}
impl Default for CombatActor {
    fn default()->Self {
        Self { hold_supported:Fact::Unknown, escort_supported:Fact::Unknown, contacts:BTreeMap::new(), native_target:Fact::Unknown,
            weapon_identity:Fact::Unknown, rearm:Fact::Unknown, ammo:Fact::Unknown,
            threats:Vec::new(), shells:Vec::new(), posts:BTreeMap::new(), extent:(0,0) }
    }
}
#[derive(Clone, Debug)]
pub struct CombatFrame {
    pub observed_at: Tick,
    pub targets: BTreeMap<ActorId,TargetPresence>,
    pub actors: BTreeMap<ActorId,CombatActor>,
}
impl CombatFrame {
    pub fn current(world:&World)->Option<&Self> {
        world.combat.as_ref().filter(|f| f.observed_at==world.tick)
    }
    pub fn contact(&self, actor:ActorId, target:ActorId)->Option<&FireContact> {
        if actor==target || actor.session!=target.session || !matches!(self.targets.get(&target),Some(TargetPresence::Hostile{..})) { return None; }
        self.actors.get(&actor)?.contacts.get(&target)
    }
    pub fn hostile_xy(&self,target:ActorId)->Option<(i32,i32)> {
        match self.targets.get(&target)? { TargetPresence::Hostile{xy,..}=>Some(*xy), _=>None }
    }
}
/// Adapted from advanced.rs MineClearanceLease::sample: an actor's own
/// weapon cycle can evidence progress. Target HP change by others cannot.
/// Require both observations to identify the same current target and weapon.
#[derive(Clone, Debug)]
pub(crate) struct FireSample {
    task:TaskId, revision:u64, tick:Tick, target:ActorId, weapon:i64,
    rearm:Option<u32>, ammo:Option<u32>,
}
impl FireSample {
    pub fn read(task:TaskId,revision:u64,tick:Tick,target:ActorId,f:&CombatActor)->Option<Self> {
        if f.native_target.known()!=Some(&Some(target)) {return None;}
        Some(Self{task,revision,tick,target,weapon:*f.weapon_identity.known()?,
            rearm:f.rearm.known().copied(),ammo:f.ammo.known().copied()})
    }
    pub fn progressed(&self, next:&Self)->bool {
        self.task==next.task && self.revision==next.revision && self.target==next.target
            && self.weapon==next.weapon && next.tick>self.tick && next.tick-self.tick<=60
            && (self.rearm.zip(next.rearm).is_some_and(|(a,b)|b>a)
                || self.ammo.zip(next.ammo).is_some_and(|(a,b)|b<a))
    }
}
