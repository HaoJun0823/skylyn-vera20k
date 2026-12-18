//! M07: bounded specialist transactions. Native commands and observations
//! are intentionally separate. A disappearing passenger/spy is not success.
use super::{HostSnapshot,Order,Report,Runtime,Role};
use super::front::rotation::Post;
use super::mobility::{Pad,distance};
use crate::{core::*,ra2::CellKey};
use std::collections::{BTreeMap,BTreeSet};
pub mod group;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Identity { pub id:ActorId,pub ty:i64 }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind { Infantry, Engineer, Spy, Wounded }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Intent { Idle, Move, Capture, Enter, Unload, Other }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Actor {
    pub who:Identity,pub at:Post,pub kind:Kind,pub intent:Intent,
    pub target:i64,pub destination:i64,pub hp:u16,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Carrier {
    pub who:Identity,pub at:Post,pub idle:bool,pub hp:u16,pub count:i64,pub space:i64,
    /// For a tracked single-passenger trip, positive current off-map proof.
    /// Count alone never establishes identity.
    pub passenger:Option<Identity>,pub landing:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TargetKind { Capture, EnemyCapture, Spy, Repair, Depot, Garrison }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Target {
    pub raw:i64,pub ty:i64,pub owner:i64,pub at:Post,pub hp:i64,pub strength:i64,
    pub kind:TargetKind,pub own:Option<ActorId>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action {
    Stage{target:Target,post:Post},
    Board{carrier:Identity,anchor:Pad},
    Unload{passenger:Identity,anchor:Pad},
    Capture{target:Target},
    Repair{target:Target},
    Infiltrate{target:Target},
    GroupBoard{q:group::Quote},
    GroupUnload{q:group::Quote},
}
impl Action {
    pub(super) fn scope(self)->Option<CommandScope>{Some(match self{
        Self::Board{..}|Self::Unload{..}=>CommandScope::SpecialistTransport,
        Self::Capture{..}=>CommandScope::SpecialistCapture,
        Self::Repair{..}=>CommandScope::SpecialistRepair,
        Self::Infiltrate{..}=>CommandScope::SpecialistSpy,
        Self::GroupBoard{q}|Self::GroupUnload{q}=>q.site.mode.scope(),
        Self::Stage{..}=>return None,
    })}
    pub fn target(self)->Option<Target>{match self{
        Self::Stage{target,..}|Self::Capture{target}|Self::Repair{target}|Self::Infiltrate{target}=>Some(target),
        _=>None,
    }}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CapturedSite{pub id:ActorId,pub ty:i64,pub at:Post,pub until:Tick}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Recruit {pub at:Tick,pub kind:Kind,pub ty:i64,pub cost:i64,pub objective:Target}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Choice { pub who:Identity,pub at:Post,pub action:Action,pub utility:u64 }
#[derive(Clone,Debug,Default)]
pub struct Frame {
    pub at:Tick,pub complete:bool,pub actors:Vec<Actor>,pub carriers:Vec<Carrier>,
    pub targets:Vec<Target>,pub choices:Vec<Choice>,
    pub groups:group::Frame,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Transfer { Entered, Exited }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct TransferEvent {
    pub at:Tick,pub kind:Transfer,pub passenger:i64,pub carrier:i64,pub space:i64,pub garrison:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Trip {
    pub passenger:Identity,pub carrier:Identity,pub anchor:Pad,pub boarded:Tick,
}
#[derive(Clone,Copy)]
struct Pending {
    task:TaskId,peer:Option<TaskId>,choice:Choice,order:Order,sent:Tick,
    event_at:Option<Tick>,confirmed:bool,timed_out:bool,restored:bool,
}
#[derive(Clone,Copy)]
struct MoveDuty { task:TaskId,choice:Choice,order:Order,sent:Tick }
#[derive(Default)]
pub(super) struct State {
    groups:group::State,
    captured:BTreeMap<(i64,i64),CapturedSite>,
    enabled:bool,
    spy_enabled:bool,
    pending:BTreeMap<CommandScope,Pending>,
    moves:BTreeMap<ActorId,MoveDuty>,
    trip:Option<Trip>,
    detached_trip:Option<Trip>,
    cooldown:BTreeMap<ActorId,Tick>,
    target_cooldown:BTreeMap<(i64,i64),Tick>,
}
/// Observation-only continuity across a same-house, same-match Runtime
/// rebuild. Retired TaskIds remain exact Gateway tokens, never new leases.
#[derive(Default)]
pub(super) struct Recovery{
    groups:group::State,
    pending:BTreeMap<CommandScope,Pending>,trip:Option<Trip>,
    target_cooldown:BTreeMap<(i64,i64),Tick>,
}
fn record_spy(p:&mut Pending,at:Tick,building:i64,spy:i64)->bool{
    if at<p.sent||at>p.sent.saturating_add(1200)||!matches!(p.choice.action,Action::Infiltrate{target}
        if target.raw==building&&p.choice.who.id.native==spy){return false;}
    p.event_at.get_or_insert(at);true
}
fn record_transfer(p:&mut Pending,e:TransferEvent)->bool{
    if e.garrison||e.space!=1||e.at<p.sent||e.at>p.sent.saturating_add(1200){return false;}
    let matches=match p.choice.action{
        Action::Board{carrier,..}=>e.kind==Transfer::Entered&&e.passenger==p.choice.who.id.native&&e.carrier==carrier.id.native,
        Action::Unload{passenger,..}=>e.kind==Transfer::Exited&&e.passenger==passenger.id.native&&e.carrier==p.choice.who.id.native,
        _=>false,
    };
    if matches{p.event_at.get_or_insert(e.at);}
    matches
}
impl Recovery{
    pub(super) fn spy_event(&mut self,at:Tick,building:i64,spy:i64)->bool{
        self.pending.get_mut(&CommandScope::SpecialistSpy).is_some_and(|p|record_spy(p,at,building,spy))
    }
    pub(super) fn transport_event(&mut self,e:TransferEvent)->bool{
        self.groups.event(e)||self.pending.get_mut(&CommandScope::SpecialistTransport).is_some_and(|p|record_transfer(p,e))
    }
}
impl State{
    pub(super) fn suspend(&mut self)->Recovery{
        let mut pending=std::mem::take(&mut self.pending);
        for p in pending.values_mut(){p.restored=true;}
        self.moves.clear(); // reversible path orders are never resumed blindly
        self.captured.clear();
        Recovery{groups:self.groups.suspend(),pending,trip:self.trip.take().or(self.detached_trip.take()),
            target_cooldown:std::mem::take(&mut self.target_cooldown)}
    }
    pub(super) fn restore(&mut self,r:Recovery){
        self.groups=r.groups;
        self.pending=r.pending;self.detached_trip=r.trip;self.trip=None;
        self.target_cooldown=r.target_cooldown;
    }
}
// Match tagged raw/type only for positive new observations. These helpers do
// not grant write permission to the old actor or infer existence off-map.
fn raw_identity(a:Identity,b:Identity)->bool{a.id.native==b.id.native&&a.ty==b.ty}
fn rebound_anchor(f:&HostSnapshot,anchor:Pad)->Option<Pad>{
    let mut rows=f.assets.iter().filter(|a|a.id.native==anchor.id.native&&a.ty==anchor.ty&&a.role==Role::Yard&&a.ready
        &&f.own_types.contains(&(a.id,a.ty)));
    let a=rows.next()?;
    if rows.next().is_some(){return None;}
    // Host still checks current anchor geometry/landing/route before writing.
    Some(Pad{id:a.id,..anchor})
}
const SCOPES:[CommandScope;4]=[CommandScope::SpecialistTransport,CommandScope::SpecialistCapture,
    CommandScope::SpecialistRepair,CommandScope::SpecialistSpy];

fn own(f:&HostSnapshot,who:Identity)->bool{
    f.own_types.contains(&(who.id,who.ty))&&f.auth.permits(who.id,Domain::Forces)
}
fn anchor_live(f:&HostSnapshot,pad:Pad)->bool{
    f.assets.iter().any(|a|a.id==pad.id&&a.ty==pad.ty&&a.ready&&a.role==Role::Yard)
}
fn target_live(f:&HostSnapshot,t:Target)->bool {
    t.raw!=0&&t.ty!=0&&t.owner!=0&&t.hp>0&&t.strength>=t.hp
        &&match t.own {
            Some(id)=>id.native==t.raw&&f.own_types.contains(&(id,t.ty)),
            None=>!f.own_handles.contains(&t.raw),
        }
}
impl Frame {
    fn actor(&self,who:Identity)->Option<&Actor>{self.actors.iter().find(|a|a.who==who)}
    fn carrier(&self,who:Identity)->Option<&Carrier>{self.carriers.iter().find(|a|a.who==who)}
    fn target(&self,t:Target)->Option<&Target>{
        self.targets.iter().find(|a|a.raw==t.raw&&a.ty==t.ty&&a.at==t.at&&a.kind==t.kind&&a.own==t.own)
    }
    fn admitted(&self,f:&HostSnapshot,q:Choice,trip:Option<Trip>,events:bool,spy_events:bool)->bool{
        if !self.complete||!own(f,q.who)||!self.choices.contains(&q){return false;}
        if let Some(t)=q.action.target(){
            if !target_live(f,t)||!self.targets.contains(&t){return false;}
        }
        if let Action::Unload{passenger,anchor}=q.action{
            return events&&trip.is_some_and(|t|t.carrier==q.who&&t.passenger==passenger&&t.anchor==anchor)
                &&anchor_live(f,anchor)&&self.carrier(q.who).is_some_and(|c|c.at==q.at&&c.at==anchor.at
                    &&c.idle&&c.hp>=60&&c.count==1&&c.passenger==Some(passenger)&&c.landing);
        }
        let Some(a)=self.actor(q.who)else{return false;};
        if a.at!=q.at||a.intent!=Intent::Idle||a.target!=0||a.destination!=0||a.hp==0{return false;}
        match q.action {
            Action::Board{carrier,anchor}=>events&&trip.is_none()&&a.kind==Kind::Infantry&&a.hp>=80
                &&own(f,carrier)&&anchor_live(f,anchor)
                &&self.carrier(carrier).is_some_and(|c|c.idle&&c.hp>=80&&c.count==0&&c.space>=1
                    &&distance(a.at,c.at)==1&&(8..=32).contains(&distance(c.at,anchor.at))),
            Action::Stage{target,post}=>{
                let kind=match target.kind{
                    TargetKind::Capture|TargetKind::EnemyCapture|TargetKind::Repair=>Kind::Engineer,
                    TargetKind::Spy=>Kind::Spy,TargetKind::Depot=>Kind::Wounded,TargetKind::Garrison=>Kind::Infantry,
                };
                a.kind==kind&&(1..=4).contains(&distance(a.at,post))
                    &&if kind==Kind::Wounded{a.hp<=55&&target.own.is_some()}
                        else{a.hp>=80&&match target.kind{
                            TargetKind::Capture|TargetKind::EnemyCapture|TargetKind::Spy=>target.own.is_none(),
                            TargetKind::Repair=>target.own.is_some()&&target.hp<target.strength,
                            TargetKind::Depot=>false,
                            TargetKind::Garrison=>self.groups.sites.iter().any(|s|s.mode==group::Mode::Garrison&&s.raw==target.raw&&s.ty==target.ty&&s.at==target.at&&s.owner==target.owner),
                        }}
            }
            Action::Capture{target}=>a.kind==Kind::Engineer&&a.hp>=80&&matches!(target.kind,TargetKind::Capture|TargetKind::EnemyCapture)&&target.own.is_none(),
            Action::Repair{target}=>a.kind==Kind::Engineer&&a.hp>=80&&target.kind==TargetKind::Repair
                &&target.own.is_some()&&target.hp<target.strength,
            Action::Infiltrate{target}=>spy_events&&a.kind==Kind::Spy&&a.hp>=80&&target.kind==TargetKind::Spy&&target.own.is_none(),
            Action::Unload{..}|Action::GroupBoard{..}|Action::GroupUnload{..}=>false,
        }
    }
}
impl Runtime {
    pub fn specialist_recruit_allowed(&self,kind:Kind)->bool{
        match kind{
            Kind::Engineer=>!self.gateway.pending(CommandScope::SpecialistCapture)
                &&!self.gateway.pending(CommandScope::SpecialistRepair),
            Kind::Spy=>self.specialist.spy_enabled&&!self.gateway.pending(CommandScope::SpecialistSpy),
            _=>false,
        }
    }
    pub(super) fn choose_specialist(&self,f:&HostSnapshot,d:&super::service::District)->Option<(super::Asset,i64,i64)>{
        use super::reinforce::Product;
        let q=f.aux_production.specialist_recruit?;
        let r=d.roster.as_ref()?;let scope=CommandScope::Infantry;
        if !f.autonomous||q.at!=f.now||q.ty==0||q.cost<=0||!self.specialist_recruit_allowed(q.kind)
            ||!target_live(f,q.objective)||self.specialist.target_cooldown.get(&(q.objective.raw,q.objective.ty)).is_some_and(|t|f.now<*t)||!matches!((q.kind,q.objective.kind),
                (Kind::Engineer,TargetKind::Capture|TargetKind::EnemyCapture|TargetKind::Repair)|(Kind::Spy,TargetKind::Spy))
            ||r.mobile.len()<4||r.infantry!=super::Line::Empty||self.spending_quarantined(f)
            ||self.yard_hold!=0||self.strategy.recovering_income()||self.gateway.pending(scope)
            ||self.service.has_lane(scope)||!self.service.retry_due(scope,f.now)
            ||f.own_types.iter().any(|(_,ty)|*ty==q.ty)
            ||f.cash.saturating_sub(self.committed_for(f)).saturating_sub(r.reserve?).saturating_sub(1000)<q.cost{
            return None;
        }
        let a=Product::Infantry.producer(f)?;
        self.l2.holder(&Resource::Actor(a.id)).is_none().then_some((a,q.ty,q.cost))
    }
    pub fn set_transport_events(&mut self,enabled:bool){self.specialist.enabled=enabled;}
    pub fn set_spy_events(&mut self,enabled:bool){self.specialist.spy_enabled=enabled;}
    pub fn spy_events_enabled(&self)->bool{self.specialist.spy_enabled}
    /// Native SpiedBy is raised after entry on the building, with the spy
    /// as other. The host trigger is filtered on the other object's owner.
    pub fn spy_event(&mut self,at:Tick,building:i64,spy:i64)->bool{
        self.specialist.pending.get_mut(&CommandScope::SpecialistSpy)
            .is_some_and(|p|record_spy(p,at,building,spy))
    }
    pub fn transport_events_enabled(&self)->bool{self.specialist.enabled}
    pub fn specialist_trip(&self)->Option<Trip>{self.specialist.trip}
    pub fn specialist_transfer_manifest(&self)->Option<Trip>{
        self.specialist.trip.or(self.specialist.detached_trip).or_else(||{
            let p=self.specialist.pending.get(&CommandScope::SpecialistTransport)?;
            match p.choice.action{
                Action::Board{carrier,anchor}=>Some(Trip{passenger:p.choice.who,carrier,anchor,boarded:p.sent}),
                _=>None,
            }
        })
    }
    pub fn specialist_targets(&self)->Vec<Target>{
        self.specialist.pending.values().filter_map(|p|p.choice.action.target()).collect()
    }
    /// Pending subjects and secondary carrier participants. Preserve raw
    /// quarantine across same-house suspension even if ActorIds were rebuilt.
    pub(super) fn specialist_base_blocked(&self)->Vec<i64>{
        let mut out=BTreeSet::new();
        for scope in SCOPES{
            if let Some(a)=self.gateway.pending_attempt(scope)
                &&let Order::Specialist{who,action,..}=a.action{
                out.insert(who.id.native);
                if let Action::Board{carrier,..}=action{out.insert(carrier.id.native);}
            }
        }
        if let Some(t)=self.specialist.detached_trip{
            out.insert(t.carrier.id.native);out.insert(t.passenger.id.native);
        }
        if let Some(a)=self.gateway.pending_attempt(CommandScope::HospitalService)
            &&let Order::Hospital{q}=a.action{out.insert(q.patient.id.native);out.insert(q.facility.id.native);}
        if let Some(q)=self.repair_interest(){out.insert(q.patient.id.native);out.insert(q.depot.id.native);}
        for q in self.pose_interests(){out.insert(q.actor.native);}
        out.into_iter().collect()
    }
    pub fn specialist_blocked(&self)->Vec<i64>{
        let mut out=self.specialist_base_blocked();
        out.extend(self.specialist.groups.blocked());out.sort_unstable();out.dedup();out
    }
    pub fn captured_sites(&self,now:Tick)->Vec<CapturedSite>{
        self.specialist.captured.values().filter(|s|now<s.until).copied().collect()
    }
    /// Bounded active observation hints, not authority.
    pub fn specialist_interests(&self)->Vec<i64>{
        let mut out:BTreeSet<_>=self.specialist_blocked().into_iter().collect();
        out.extend(self.specialist.groups.interests());
        for p in self.specialist.pending.values(){if let Some(t)=p.choice.action.target(){out.insert(t.raw);}}
        for p in self.specialist.moves.values(){out.insert(p.choice.who.id.native);}
        if let Some(t)=self.specialist.trip{out.insert(t.carrier.id.native);out.insert(t.passenger.id.native);}
        // Pending unload needs the returning passenger prioritized, too.
        for p in self.specialist.pending.values(){
            if let Action::Unload{passenger,..}=p.choice.action{out.insert(passenger.id.native);}
        }
        out.into_iter().collect()
    }
    /// Exact pending passenger/transport pair only. The event is still not
    /// enough to release a guarded command without a later native snapshot.
    pub fn transport_event(&mut self,e:TransferEvent)->bool{
        self.specialist.groups.event(e)||self.specialist.pending.get_mut(&CommandScope::SpecialistTransport)
            .is_some_and(|p|record_transfer(p,e))
    }
    /// Host can cheaply reconcile old writes on ordinary callbacks without
    /// running enemy/route searches or creating another tactical attempt.
    pub fn specialist_observation_due(&self)->bool{
        !self.specialist.pending.is_empty()||self.specialist.detached_trip.is_some()
            ||self.specialist.trip.is_some()||!self.specialist.moves.is_empty()||self.specialist.groups.due()
    }
    fn resume_trip(&mut self,f:&HostSnapshot,frame:&Frame){
        let Some(t)=self.specialist.detached_trip else{return;};
        if self.gateway.pending(CommandScope::SpecialistTransport){return;}
        // A complete on-map census rules out the original transport at this
        // instant, but is not evidence that the passenger arrived.
        if !f.own_types.iter().any(|(id,ty)|id.native==t.carrier.id.native&&*ty==t.carrier.ty){
            self.specialist.detached_trip=None;return;
        }
        let Some(c)=frame.carriers.iter().find(|c|raw_identity(c.who,t.carrier)&&own(f,c.who))else{return;};
        if c.count==0||c.count>1{
            // No remaining single-passenger duty; no completion/credit.
            self.specialist.detached_trip=None;return;
        }
        if c.count!=1||c.passenger!=Some(t.passenger)||f.own_handles.contains(&t.passenger.id.native){return;}
        let Some(anchor)=rebound_anchor(f,t.anchor)else{return;};
        let fresh=Trip{carrier:c.who,anchor,..t};
        self.specialist.detached_trip=None;self.specialist.trip=Some(fresh);
        self.seed_ferry_goal(fresh.carrier.id,fresh.anchor,(fresh.passenger.id.native,fresh.passenger.ty));
    }
    pub(super) fn observe_specialists(&mut self,f:&HostSnapshot,frame:&Frame)->Report{
        if !f.autonomous||frame.at!=f.now||f.stamp.tick!=f.now{return Report::Waiting;}
        let now=f.now;let mut report=self.observe_groups(f,frame);
        self.specialist.captured.retain(|_,s|now<s.until&&f.own_types.contains(&(s.id,s.ty)));
        self.specialist.cooldown.retain(|_,t|now<*t);
        self.specialist.target_cooldown.retain(|_,t|now<*t);
        // Reconciliation runs on incomplete enemy scans too. Own records
        // are independently exact; the complete flag gates new actions.
        for scope in SCOPES{
            let Some(mut p)=self.specialist.pending.get(&scope).copied()else{continue;};
            if now<=p.sent{continue;}
            let q=p.choice;
            if let Some(a)=frame.actors.iter().find(|a|if p.restored{raw_identity(a.who,q.who)}else{a.who==q.who})
                &&own(f,a.who)&&a.intent==Intent::Capture&&q.action.target().is_some_and(|t|a.target==t.raw||a.destination==t.raw){
                p.confirmed=true;
            }
            let mut new_trip=None;
            let mut delivered=false;
            let done=match q.action{
                Action::Board{carrier,anchor}=>{
                    let current=if p.restored{
                        frame.carriers.iter().find(|c|raw_identity(c.who,carrier)&&own(f,c.who))
                    }else{frame.carrier(carrier).filter(|c|own(f,c.who))};
                    let arrived=p.event_at.is_some_and(|at|at<=now)&&!f.own_handles.contains(&q.who.id.native)
                        &&current.is_some_and(|c|c.count==1&&c.passenger==Some(q.who));
                    if arrived{if let Some(c)=current{new_trip=Some(Trip{passenger:q.who,carrier:c.who,anchor,boarded:now});}}
                    arrived
                }
                Action::Unload{passenger,anchor}=>{
                    // Passenger is a current fresh on-map incarnation. No
                    // transfer of the old actor's lease or permission.
                    let current=if p.restored{frame.carriers.iter().find(|c|raw_identity(c.who,q.who)&&own(f,c.who))}
                        else{frame.carrier(q.who).filter(|c|own(f,c.who))};
                    delivered=p.event_at.is_some_and(|at|at<=now)
                        &&current.is_some_and(|c|c.count==0&&distance(c.at,anchor.at)<=2)
                        &&frame.actors.iter().any(|a|a.who.id.native==passenger.id.native&&a.who.ty==passenger.ty
                            &&a.who.id!=passenger.id&&own(f,a.who)&&distance(a.at,anchor.at)<=4&&a.hp>0);
                    delivered
                }
                Action::Capture{target}=>{
                    // Exact formerly visible position/type is now an own
                    // live building. Objective achieved, not kill/causal credit.
                    frame.targets.iter().any(|t|t.raw==target.raw&&t.ty==target.ty&&t.at==target.at
                        &&t.owner!=target.owner&&t.own.is_some()&&target_live(f,*t))
                }
                Action::Repair{target}=>{
                    let current=if p.restored{frame.targets.iter().find(|t|t.raw==target.raw&&t.ty==target.ty&&t.at==target.at
                        &&t.kind==target.kind&&t.own.is_some()&&target_live(f,**t))}else{frame.target(target)};
                    p.confirmed&&!f.own_handles.contains(&q.who.id.native)&&current
                        .is_some_and(|t|t.owner==target.owner&&t.hp>target.hp&&t.hp==t.strength)
                }
                // Exact SpiedBy plus subsequent absence establishes the
                // native entry transaction, not a class-specific stolen effect.
                Action::Infiltrate{..}=>p.event_at.is_some_and(|at|at<=now)&&!f.own_handles.contains(&q.who.id.native),
                Action::Stage{..}|Action::GroupBoard{..}|Action::GroupUnload{..}=>false,
            };
            if done&&self.gateway.effect(scope,p.task,&p.order,now){
                if !p.restored{
                    self.l2.observe(p.task,Evidence::Satisfied,now);
                    self.l2.cancel(p.task);
                    if let Some(peer)=p.peer{self.l2.cancel(peer);}
                }
                self.specialist.pending.remove(&scope);
                if let Action::Capture{target}=q.action{
                    if let Some(t)=frame.targets.iter().find(|t|t.raw==target.raw&&t.ty==target.ty&&t.at==target.at
                        &&t.owner!=target.owner&&t.own.is_some()&&target_live(f,**t)){
                        if let Some(id)=t.own{
                            if self.specialist.captured.len()>=8{
                                if let Some(key)=self.specialist.captured.iter().min_by_key(|(_,s)|s.until).map(|(k,_)|*k){self.specialist.captured.remove(&key);}
                            }
                            self.specialist.captured.insert((t.raw,t.ty),CapturedSite{id,ty:t.ty,at:t.at,until:now.saturating_add(3600)});
                        }
                    }
                }
                if let Some(t)=q.action.target(){
                    self.specialist.target_cooldown.insert((t.raw,t.ty),now.saturating_add(1800));
                }
                if let Some(t)=new_trip{
                    if p.restored{
                        // Rebind only upon a fresh current actor, anchor and
                        // exact manifest. No restored ferry lease.
                        self.specialist.detached_trip=Some(t);
                    }else{
                        self.specialist.trip=Some(t);
                        self.seed_ferry_goal(t.carrier.id,t.anchor,(t.passenger.id.native,t.passenger.ty));
                    }
                }
                if delivered{
                    self.specialist.trip=None;self.specialist.detached_trip=None;
                    self.clear_ferry_goal(q.who.id);
                    if let Some(c)=frame.carriers.iter().find(|c|raw_identity(c.who,q.who)&&own(f,c.who)){
                        self.clear_ferry_goal(c.who.id);
                        self.specialist.cooldown.insert(c.who.id,now.saturating_add(300));
                    }
                }
                report=Report::Observed;
            }else{
                if !p.timed_out&&now.saturating_sub(p.sent)>=900{
                    self.gateway.time_out(scope);p.timed_out=true;
                    if !p.restored{
                        self.l2.cancel(p.task);
                        if let Some(peer)=p.peer{self.l2.cancel(peer);}
                    }
                }
                self.specialist.pending.insert(scope,p);
            }
        }
        let move_ids:Vec<_>=self.specialist.moves.keys().copied().collect();
        for id in move_ids{
            let Some(d)=self.specialist.moves.get(&id).copied()else{continue;};
            let Action::Stage{post,..}=d.choice.action else{continue;};
            let arrived=now>d.sent&&frame.actor(d.choice.who).is_some_and(|a|own(f,a.who)&&a.at==post&&a.intent==Intent::Idle&&a.target==0&&a.destination==0);
            if arrived{
                self.gateway.observe_reversible(id,d.task,1,&d.order,now);
                self.l2.observe(d.task,Evidence::Satisfied,now);report=Report::Observed;
            }
            if arrived||now.saturating_sub(d.sent)>=240||!f.own_types.contains(&(id,d.choice.who.ty)){
                self.l2.cancel(d.task);self.specialist.moves.remove(&id);
                self.specialist.cooldown.insert(id,now.saturating_add(if arrived{30}else{180}));
            }
        }
        // An unauthorized or changed manifest cannot create an unload
        // ticket. Missing detailed rows remain unknown, not empty cargo.
        if let Some(t)=self.specialist.trip
            &&!self.gateway.pending(CommandScope::SpecialistTransport)
            &&(!f.own_types.contains(&(t.carrier.id,t.carrier.ty))
                ||!anchor_live(f,t.anchor)
                ||frame.carrier(t.carrier).is_some_and(|c|c.count==0||c.count>1
                    ||c.passenger.is_some_and(|p|p!=t.passenger))){
            self.specialist.trip=None;self.clear_ferry_goal(t.carrier.id);
        }
        self.resume_trip(f,frame);
        report
    }
    pub(super) fn specialist_step(&mut self,f:&HostSnapshot,frame:&Frame,
        sink:&mut impl CommandSink<Order>)->(Report,bool){
        if !f.autonomous||frame.at!=f.now||f.stamp.tick!=f.now{return(Report::Waiting,false);}
        let now=f.now;
        let report=self.observe_specialists(f,frame);
        let (group_report,attempted)=self.group_step(f,frame,sink);
        if attempted{return(if group_report==Report::Submitted{group_report}else{report},true);}
        let blocked=self.specialist_blocked();
        let mut candidates=frame.choices.clone();
        candidates.sort_by_key(|q|(std::cmp::Reverse(q.utility),q.who.id));
        for q in candidates{
            if q.who.id.session!=self.session||blocked.contains(&q.who.id.native)
                ||self.specialist.trip.is_some_and(|t|t.carrier==q.who&&!matches!(q.action,Action::Unload{..}))
                ||self.specialist.cooldown.contains_key(&q.who.id)||self.specialist.moves.contains_key(&q.who.id)
                ||self.l2.holder(&Resource::Actor(q.who.id)).is_some()
                ||q.action.scope().is_some_and(|s|self.gateway.pending(s))
                ||q.action.target().is_some_and(|t|self.specialist.target_cooldown.contains_key(&(t.raw,t.ty)))
                ||matches!(q.action,Action::Stage{target,..} if match target.kind{
                    TargetKind::Capture|TargetKind::EnemyCapture=>self.gateway.pending(CommandScope::SpecialistCapture),
                    TargetKind::Repair=>self.gateway.pending(CommandScope::SpecialistRepair),
                    TargetKind::Spy=>!self.specialist.spy_enabled||self.gateway.pending(CommandScope::SpecialistSpy),
                    TargetKind::Depot=>false,
                    TargetKind::Garrison=>self.gateway.pending(CommandScope::SpecialistGarrison),
                })
                ||!frame.admitted(f,q,self.specialist.trip,self.specialist.enabled,self.specialist.spy_enabled){continue;}
            let order=Order::Specialist{who:q.who,at:q.at.cell,action:q.action};
            let mut claims=Vec::new();
            if let Action::Stage{post,..}=q.action{claims.push(Resource::Shared(format!("combat.post:{}",post.cell.0)));}
            if let Some(t)=q.action.target(){claims.push(Resource::Shared(format!("specialist.target:{}",t.raw)));}
            let mut specs=vec![TaskSpec{actor:q.who.id,domain:Domain::Forces,goal:order,claims,
                deadline:now.saturating_add(1200),no_progress_limit:1200}];
            if let Action::Board{carrier,..}=q.action{
                if blocked.contains(&carrier.id.native){continue;}
                specs.push(TaskSpec{actor:carrier.id,domain:Domain::Forces,goal:order,claims:vec![],
                    deadline:now.saturating_add(1200),no_progress_limit:1200});
            }
            let Ok(ids)=self.l2.assign_batch(specs,&f.auth,now)else{continue;};
            let task=ids[0];
            let proposal=Proposal{actor:q.who.id,task,revision:1,domain:Domain::Forces,action:order};
            let result=self.submit_order(proposal,f,sink);
            if result==Submit::Submitted{
                if let Some(scope)=q.action.scope(){
                    self.specialist.pending.insert(scope,Pending{task,peer:ids.get(1).copied(),choice:q,order,sent:now,
                        event_at:None,confirmed:false,timed_out:false,restored:false});
                }else{
                    self.specialist.moves.insert(q.who.id,MoveDuty{task,choice:q,order,sent:now});
                }
                return (Report::Submitted,true);
            }
            for id in ids{self.l2.cancel(id);}
            self.specialist.cooldown.insert(q.who.id,now.saturating_add(90));
            return (report,true);
        }
        (report,false)
    }
}
