//! Same-house production obligations survive rebuilding the Runtime. Actor
//! leases do not survive; a later paid product must acquire a fresh lease.
use super::{HostSnapshot, Line, Order, Runtime, Role};
use crate::{core::{ActorId,Domain,Evidence},ra2::CellKey};
use crate::core::{CommandScope, Gateway, Tick, TaskId};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Quote {
    ty: i64,
    cost: i64,
    sent: Tick,
}

// A guarded Train/Collect can complete while no Runtime exists. Retain only
// observation data for that attempt, never the old actor authority.
#[derive(Clone)]
pub(super) struct Delivery {
    pub scope:CommandScope,pub task:TaskId,pub action:Order,pub sent:Tick,
    pub ty:i64,pub before:BTreeSet<i64>,
}
// Ready building objects are off-map until native placement reveals them.
#[derive(Clone)]
struct Placement { actor:ActorId, task:TaskId, action:Order, sent:Tick, before:BTreeSet<i64>, detached:bool }
/// Host-projected cell witness for an initial MCV. Native small foundations
/// land at the unit cell; larger foundations land one cell NW. When native
/// art size is unknown, both exact possibilities are retained, never a radius.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct InitialSite{
    pub tick:Tick,pub actor:ActorId,pub from:i64,pub into:i64,pub at:CellKey,
    pub origins:[Option<CellKey>;2],
}
impl InitialSite{
    pub fn observed(self,f:&HostSnapshot)->bool{
        self.tick==f.now&&f.stamp.tick==f.now&&f.own_pages>0&&self.from!=0&&self.into!=0
            &&self.at.0!=0&&self.origins.iter().flatten().any(|c|c.0!=0)
            &&self.origins.iter().flatten().all(|c|c.0!=0)
            &&f.own_handles.contains(&self.actor.native)&&f.own_types.contains(&(self.actor,self.from))
            &&f.assets.iter().any(|a|a.id==self.actor&&a.ty==self.from
                &&a.role==Role::Maker(self.into)&&a.cell==self.at)
    }
    pub fn admitted(self,f:&HostSnapshot)->bool{
        self.observed(f)&&f.auth.permits(self.actor,Domain::Forces)
            &&f.auth.permits(self.actor,Domain::Production)
            &&f.assets.iter().any(|a|a.id==self.actor&&a.ready)
    }
}
#[derive(Clone)]
struct InitialDeployment{
    task:TaskId,action:Order,sent:Tick,raw:i64,actor:ActorId,from:i64,into:i64,
    before:BTreeSet<i64>,origins:BTreeSet<CellKey>,
}
#[derive(Default)]
pub(super) struct Ledger {
    quotes: BTreeMap<CommandScope, Quote>,
    deliveries:BTreeMap<CommandScope,Delivery>,
    placements:BTreeMap<CommandScope,Placement>,
    initial:Option<InitialDeployment>,
    pub(super) repair:Option<super::maintenance::Pending>,
    pub(super) poses:BTreeMap<i64,super::ground_ops::PendingPose>,
    // A contradictory record is not a license to reuse either quote.
    conflicting: bool,
}

impl HostSnapshot {
    pub(super) fn production_lines(&self) -> [(CommandScope, Line); 6] {
        let (vehicle, infantry) = self.native_land.unwrap_or_else(|| (
            self.district.as_ref().map_or(Line::Contested, |d| d.vehicle),
            self.district.as_ref().and_then(|d| d.roster.as_ref())
                .map_or(Line::Contested, |r| r.infantry),
        ));
        [
            (CommandScope::Building, self.line),
            (CommandScope::Defense, self.auxiliary.defense),
            (CommandScope::Vehicle, vehicle),
            (CommandScope::Infantry, infantry),
            (CommandScope::Naval, self.auxiliary.naval),
            (CommandScope::Aircraft, self.auxiliary.aircraft),
        ]
    }
    /// Same-frame complete native census, strictly later than the attempt.
    pub(super) fn complete_after(&self,sent:Tick)->bool{
        self.stamp.tick==self.now&&self.own_pages>0&&self.now>sent
    }
    /// A new incarnation of the same raw handle is not a delivery. Unknown,
    /// ambiguous or out-of-order evidence cannot release paid scope/debt.
    pub(super) fn unique_delivery(&self,ty:i64,before:&BTreeSet<i64>,sent:Tick)->bool{
        if !self.complete_after(sent){return false;}
        let mut new=self.own_types.iter().filter(|(id,t)|*t==ty
            &&self.own_handles.contains(&id.native)&&!before.contains(&id.native));
        new.next().is_some()&&new.next().is_none()
    }
    pub(super) fn native_line(&self, scope: CommandScope) -> Line {
        self.production_lines().into_iter().find(|(s, _)| *s == scope)
            .map_or(Line::Contested, |(_, line)| line)
    }
}

impl Ledger {
    pub(super) fn placed(&mut self,scope:CommandScope,actor:ActorId,task:TaskId,action:Order,f:&HostSnapshot){
        if let (CommandScope::Deployment(raw),Order::Deploy{from,into,at})=(scope,action){
            // Initial deploy admission already checked the exact projected
            // site and dual grant. Keep native evidence only across rearm.
            if let Some(q)=f.aux_production.initial_sites.iter().copied().find(|q|
                q.actor.native==raw&&q.from==from&&q.into==into&&q.at==at&&q.admitted(f)){
                self.initial=Some(InitialDeployment{task,action,sent:f.now,raw,actor:q.actor,from,into,
                    before:f.own_handles.iter().copied().collect(),origins:q.origins.into_iter().flatten().collect()});
            }
        }
        if matches!(action,Order::Place(..)|Order::PlaceDefense(..)){
            self.placements.insert(scope,Placement{actor,task,action,sent:f.now,
                before:f.own_handles.iter().copied().collect(),detached:false});
        }
    }

    pub(super) fn initial_pending(&self)->bool{self.initial.is_some()}
    pub(super) fn record(&mut self, scope: CommandScope, ty: i64, cost: i64, sent: Tick) {
        let quote = Quote { ty, cost, sent };
        if cost <= 0 || self.quotes.get(&scope).is_some_and(|old| *old != quote) {
            self.conflicting = true;
            return;
        }
        self.quotes.insert(scope, quote);
    }

    fn ready(scope: CommandScope, quote: Quote, f: &HostSnapshot) -> bool {
        f.autonomous && f.stamp.tick==f.now && f.now > quote.sent && f.native_line(scope) == Line::Ready(quote.ty)
    }

    pub(super) fn observe(&mut self, f: &HostSnapshot) {
        self.quotes.retain(|scope, quote| !Self::ready(*scope, *quote, f));
    }

    pub(super) fn reserved(&self, f: Option<&HostSnapshot>) -> i64 {
        self.quotes.iter().filter_map(|(&scope, &quote)| {
            (!f.is_some_and(|frame| Self::ready(scope, quote, frame))).then_some(quote.cost)
        }).fold(0, i64::saturating_add).saturating_add(self.repair.map_or(0,|p|p.q.reserve))
    }

    pub(super) fn matches_busy(&self, scope: CommandScope, line: Line, ty: i64, now: Tick) -> bool {
        line == Line::Busy(ty) && self.quotes.get(&scope)
            .is_some_and(|q| q.ty == ty && now > q.sent)
    }

    pub(super) fn unresolved(&self, scope: CommandScope) -> bool {
        self.conflicting || self.quotes.contains_key(&scope)
    }

    pub(super) fn quarantines(&self, f: &HostSnapshot) -> bool {
        self.conflicting || self.quotes.iter().any(|(&scope, q)| {
            // Matching Busy retains the full quote while independent strips
            // may spend the remaining wallet. Empty, mismatch, and missing
            // evidence cannot prove cancellation or settlement.
            !f.autonomous || !self.matches_busy(scope, f.native_line(scope), q.ty, f.now)
        })
    }
}

/// Portable only within the same house and same native match. The adapter
/// checks viewer identity; no actor incarnation, authority, or task is copied.
pub struct SuspendedProduction {
    gateway: Gateway<Order>,
    ledger: Ledger,
    expansion:super::expansion::Recovery,
    ability:super::ability::Recovery,
    hospital:super::hospital::Recovery,
    specialist:super::specialist::Recovery,
    long_game_coverage:super::long_game::Coverage,
}
impl SuspendedProduction{
    pub fn ability_event(&mut self,at:Tick,type_id:i32,cell:i64)->bool{self.ability.event(at,type_id,cell)}
    pub fn spy_event(&mut self,at:Tick,building:i64,spy:i64)->bool{self.specialist.spy_event(at,building,spy)}
    pub fn transport_event(&mut self,e:super::specialist::TransferEvent)->bool{self.specialist.transport_event(e)}
}

impl Runtime {
    /// Both active and detached initial deployments use one exact effect
    /// witness. A changed incarnation, queued hint, wrong-site yard or a
    /// partial census can never complete the transaction.
    pub(super) fn observe_initial_deployment(&mut self,f:&HostSnapshot)->bool{
        let Some(p)=self.recovered.initial.as_mut()else{return false;};
        let scope=CommandScope::Deployment(p.raw);
        if !self.gateway.pending_attempt(scope).is_some_and(|a|
            a.task==p.task&&a.action==p.action&&a.tick==p.sent){return false;}
        if f.stamp.tick!=f.now||f.own_pages==0||f.now<=p.sent{return false;}
        if f.own_handles.contains(&p.raw){
            // Native fallback movement is not a new command. Learn only
            // positive same-house maker positions within the original window.
            if f.now<=p.sent.saturating_add(900){
                for q in f.aux_production.initial_sites.iter().filter(|q|
                    q.actor==p.actor&&q.actor.native==p.raw&&q.from==p.from&&q.into==p.into&&q.observed(f)){
                    for origin in q.origins.iter().flatten(){
                        if p.origins.len()<16{p.origins.insert(*origin);}
                    }
                }
            }
            return false;
        }
        let mut new=f.assets.iter().filter(|a|a.role==Role::Yard&&a.ty==p.into&&a.ready
            &&p.origins.contains(&a.cell)&&!p.before.contains(&a.id.native)
            &&f.own_handles.contains(&a.id.native)&&f.own_types.contains(&(a.id,a.ty)));
        if new.next().is_none()||new.next().is_some(){return false;}
        let (task,action,actor)=(p.task,p.action,p.actor);
        if !self.gateway.effect(scope,task,&action,f.now){return false;}
        self.recovered.initial=None;
        if self.job.is_some_and(|j|j.id==task&&j.command==action&&j.source.id==actor){
            self.l2.observe(task,Evidence::Satisfied,f.now);
            self.l2.cancel(task);
            self.job=None;
        }
        true
    }
    pub(super) fn observe_detached_deliveries(&mut self,f:&HostSnapshot)->bool{
        let mut observed=false;
        let quotes=&mut self.recovered.quotes;
        let gateway=&mut self.gateway;
        self.recovered.deliveries.retain(|&scope,d|{
            if !gateway.pending_attempt(scope).is_some_and(|a|a.task==d.task&&a.action==d.action&&a.tick==d.sent){return false;}
            if f.native_line(scope)!=Line::Empty||!f.unique_delivery(d.ty,&d.before,d.sent){return true;}
            if gateway.effect(scope,d.task,&d.action,f.now){
                if matches!(d.action,Order::Train(..))&&quotes.get(&scope).is_some_and(|q|q.ty==d.ty&&q.sent==d.sent){
                    quotes.remove(&scope);
                }
                observed=true;
                return false;
            }
            true
        });
        observed
    }
    /// The same proof is required for live and retired Place attempts, even
    /// when an old anchor no longer has a lease. No count-only completion.
    pub(super) fn settle_placement(&mut self,scope:CommandScope,f:&HostSnapshot)->bool{
        let Some(p)=self.recovered.placements.get(&scope) else{return false;};
        if !self.gateway.pending_attempt(scope).is_some_and(|a|a.task==p.task&&a.action==p.action&&a.tick==p.sent){return false;}
        if !f.complete_after(p.sent)||f.native_line(scope)!=Line::Empty{return false;}
        let (ty,cell)=match p.action{Order::Place(ty,cell)|Order::PlaceDefense(ty,cell)=>(ty,cell),_=>return false};
        let mut new=f.assets.iter().filter(|a|a.ty==ty&&a.cell==cell&&a.ready
            &&matches!(a.role,super::Role::Building(_)|super::Role::Yard)
            &&f.own_types.contains(&(a.id,a.ty))&&f.own_handles.contains(&a.id.native)
            &&!p.before.contains(&a.id.native));
        if new.next().is_none()||new.next().is_some(){return false;}
        let (actor,task,action,sent,detached)=(p.actor,p.task,p.action,p.sent,p.detached);
        if !self.gateway.effect(scope,task,&action,f.now){return false;}
        self.recovered.placements.remove(&scope);
        let job=match scope{
            CommandScope::Building=>&mut self.job,
            CommandScope::Defense=>&mut self.defense_job,
            _=>return true,
        };
        if !detached&&job.is_some_and(|j|j.id==task&&j.command==action&&j.sent==sent&&j.source.id==actor){
            self.l2.observe(task,Evidence::Satisfied,f.now);
            self.l2.cancel(task);
            *job=None;
        }
        true
    }
    pub(super) fn observe_detached_placements(&mut self,f:&HostSnapshot)->bool{
        let mut observed=false;
        for scope in [CommandScope::Building,CommandScope::Defense]{
            if self.recovered.placements.get(&scope).is_some_and(|p|p.detached){
                observed|=self.settle_placement(scope,f);
            }
        }
        observed
    }
    pub(super) fn capture_unpaid(&mut self) {
        for d in self.service.detached_deliveries() {
            if self.gateway.pending_attempt(d.scope).is_some_and(|a|a.task==d.task&&a.action==d.action&&a.tick==d.sent){
                self.recovered.deliveries.insert(d.scope,d);
            }
        }
        if let Some(j) = self.job
            && let Order::Queue(ty) = j.command
            && !j.paid
        {
            self.recovered.record(CommandScope::Building, ty, j.cost, j.sent);
        }
        if let Some(j) = self.defense_job
            && let Order::QueueDefense(ty) = j.command
            && !j.paid
        {
            self.recovered.record(CommandScope::Defense, ty, j.cost, j.sent);
        }
        for (scope, ty, cost, sent) in self.service.unpaid_quotes() {
            self.recovered.record(scope, ty, cost, sent);
        }
    }

    /// Consume suspension data when retiring a Runtime. Its old task and
    /// identity ledger must not be used again after this move.
    pub fn suspend_production(&mut self) -> SuspendedProduction {
        self.capture_unpaid();
        let expansion=self.expansion.suspend();
        let ability=self.ability.suspend();
        let hospital=self.hospital.suspend();
        let specialist=self.specialist.suspend();
        for p in self.recovered.placements.values_mut(){p.detached=true;}
        if let Some(p)=self.recovered.repair.as_mut(){p.detached=true;}
        for p in self.recovered.poses.values_mut(){p.detached=true;}
        SuspendedProduction {
            expansion,ability,hospital,specialist,
            long_game_coverage:std::mem::take(&mut self.long_game.coverage),
            gateway: self.take_pending_orders(),
            ledger: std::mem::take(&mut self.recovered),
        }
    }

    /// Restore onto a fresh Runtime, not onto one with existing attempts.
    pub fn restore_production(&mut self, suspended: SuspendedProduction) {
        self.recovered = suspended.ledger;
        self.expansion.restore(suspended.expansion);
        self.ability.restore(suspended.ability);
        self.hospital.restore(suspended.hospital);
        self.specialist.restore(suspended.specialist);
        self.long_game.coverage=suspended.long_game_coverage;
        self.restore_pending_orders(suspended.gateway);
    }
}
