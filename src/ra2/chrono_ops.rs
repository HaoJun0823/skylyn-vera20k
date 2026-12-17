//! Native unpaid Chronosphere PreClick / ChronoWarp PostClick sequence.
//! Both calls use existing Launch and the sole Gateway. A host's queued
//! command, selected source, started warp and completed transfer differ.
use crate::core::*;
use super::{ability::{AbilityId,LaunchAttempt},combat::{CombatFrame,TargetPresence},
    l0::chrono::{self,Cell,ChronoSurvey},world::{World,CellKey,Goal,Action,Mode}};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_OPERATIONS:usize=16;
pub const MAX_HISTORY:usize=128;
pub const MAX_CANDIDATES:usize=128;
pub const MAX_MEMBERS:usize=128;
pub const MAX_RECEIPTS:usize=4096;
pub const MAX_DURATION:Tick=900;
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct Pair{pub source:ActorId,pub select:AbilityId,pub warp:AbilityId}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Request{
    pub pair:Pair,pub source_cell:CellKey,pub destination_cell:CellKey,
    pub target:ActorId,pub min_score:i64,pub deadline:Tick,pub no_progress_limit:Tick,
}
#[derive(Clone,Debug)]
pub struct SourceMember{
    pub eligible:Fact<bool>,pub mechanical_ground:Fact<bool>,pub cargo_free:Fact<bool>,
    pub manual:Fact<bool>,pub warping:Fact<bool>,pub native_destination:Fact<Option<CellKey>>,
    pub native_target:Fact<Option<ActorId>>,
}
#[derive(Clone,Debug)]
pub struct LandingProof{
    pub visible:Fact<bool>,pub playfield:Fact<bool>,pub walkable:Fact<bool>,
    pub connected:Fact<bool>,pub control_safe:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct Candidate{
    pub source_cell:CellKey,pub destination_cell:CellKey,pub extent:Cell,
    pub survey:ChronoSurvey,
    pub landings:BTreeMap<ActorId,LandingProof>,
    /// Exact complete native receiver/source-footprint enumeration; any
    /// extra affected actor (including a noneligible object) invalidates it.
    pub affected:BTreeSet<ActorId>,
    pub source_members:BTreeMap<ActorId,SourceMember>,
    pub target_invulnerable:Fact<bool>,pub target_protected:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct Offer{
    pub pair_supported:Fact<bool>,pub unpaid_pair:Fact<bool>,
    pub source_ready:Fact<bool>,pub warp_ready:Fact<bool>,
    /// Native selected source bound by the adapter to the first exact attempt.
    pub selected:Fact<Option<LaunchAttempt>>,pub candidates:Vec<Candidate>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Effect{
    Selected,Started,NoEffect,
    /// Positive native termination: no outstanding selection or future
    /// displacement caused by this exact attempt. Not an arrival receipt.
    Cleared,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Receipt{pub attempt:LaunchAttempt,pub observed_at:Tick,pub effect:Effect}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ArrivalReceipt{
    pub attempt:LaunchAttempt,pub actor:ActorId,pub observed_at:Tick,
    pub origin:CellKey,pub landing:CellKey,
}
#[derive(Clone,Debug)]
pub struct ArrivalState{pub warping:Fact<bool>,pub eligible:Fact<bool>,pub native_attack_target:Fact<Option<ActorId>>}
#[derive(Clone,Debug)]
pub struct Frame{
    pub observed_at:Tick,pub offers:BTreeMap<Pair,Offer>,
    pub receipts:Vec<Receipt>,pub arrivals:Vec<ArrivalReceipt>,
    pub arrival_state:BTreeMap<ActorId,ArrivalState>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct MemberPlan{pub origin:Cell,pub landing:Cell,pub origin_cell:CellKey,pub landing_cell:CellKey}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Formation{
    pub source:Cell,pub destination:Cell,pub target_xy:Cell,
    pub members:BTreeMap<ActorId,MemberPlan>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Stage{Selecting,SourcePending,Selected,WarpPending,Arriving,Completed,Aborted}
#[derive(Clone,Debug)]
pub struct Operation{
    pub id:TaskId,pub source_task:TaskId,pub request:Request,pub formation:Formation,
    pub assignments:BTreeMap<ActorId,TaskId>,pub stage:Stage,
    pub source_attempt:Option<LaunchAttempt>,pub warp_attempt:Option<LaunchAttempt>,
    pub stopped:bool,pub confirmed:BTreeSet<ActorId>,
}
impl Operation{
    pub fn active(&self)->bool{!matches!(self.stage,Stage::Completed|Stage::Aborted)}
    pub fn holds(&self,a:ActorId)->bool{self.active()&&(a==self.request.pair.source||self.assignments.contains_key(&a))}
    pub fn has_task(&self,id:TaskId)->bool{self.active()&&(id==self.id||id==self.source_task||self.assignments.values().any(|&t|t==id))}
}
fn yes(v:&Fact<bool>)->bool{v.known()==Some(&true)}
fn no(v:&Fact<bool>)->bool{v.known()==Some(&false)}
fn xy(c:Cell)->(i32,i32){(i32::from(c.0),i32::from(c.1))}
pub fn current(w:&World)->Option<&Frame>{
    w.chrono.as_ref().filter(|f|w.graph.is_none()&&f.observed_at==w.tick
        &&f.offers.len()<=MAX_OPERATIONS&&f.receipts.len()<=MAX_RECEIPTS
        &&f.arrivals.len()<=MAX_RECEIPTS&&f.arrival_state.len()<=MAX_OPERATIONS*MAX_MEMBERS)
}
fn offer(w:&World,p:Pair)->Option<&Offer>{
    let o=current(w)?.offers.get(&p)?;
    if p.select==p.warp||!w.authority.permits(p.source,Domain::Abilities)
        ||!yes(&o.pair_supported)||!yes(&o.unpaid_pair)||o.candidates.len()>MAX_CANDIDATES{return None;}
    Some(o)
}
pub(crate) fn typed_ability(w:&World,source:ActorId,ability:AbilityId)->bool{
    w.chrono.as_ref().is_some_and(|f|f.offers.len()>MAX_OPERATIONS||f.offers.keys().any(|p|p.source==source&&(p.select==ability||p.warp==ability)))
}
fn target_visible(w:&World,target:ActorId,at:Cell)->bool{
    matches!(CombatFrame::current(w).and_then(|f|f.targets.get(&target)),
        Some(TargetPresence::Hostile{xy:p,health}) if *p==xy(at)&&health.known().is_some_and(|&h|h>0))
}
/// Reconstruct the exact native formation and L0 value. Native readiness of
/// each click is separate from geometry still being admissible.
pub fn candidate(w:&World,r:&Request,selected:Option<LaunchAttempt>)->Option<(Formation,i64)>{
    if r.target==r.pair.source||r.target.session!=r.pair.source.session
        ||r.source_cell==r.destination_cell||r.deadline<=w.tick||r.no_progress_limit==0||r.min_score<0{return None;}
    let o=offer(w,r.pair)?;
    if o.selected.known()!=Some(&selected)||(if selected.is_none(){!yes(&o.source_ready)}else{!yes(&o.warp_ready)}){return None;}
    let mut found=o.candidates.iter().filter(|c|c.source_cell==r.source_cell&&c.destination_cell==r.destination_cell&&c.survey.target==r.target);
    let c=found.next()?;
    if found.next().is_some()||c.survey.members.len()>MAX_MEMBERS||c.affected.len()>MAX_MEMBERS
        ||c.source_members.len()>MAX_MEMBERS||c.landings.len()>MAX_MEMBERS||c.survey.source==c.survey.destination
        ||!no(&c.target_invulnerable)||!no(&c.target_protected)||!target_visible(w,r.target,c.survey.target_cell)
        ||c.affected!=c.survey.members.keys().copied().collect::<BTreeSet<_>>()||c.source_members.keys().copied().collect::<BTreeSet<_>>()!=c.affected
        ||c.landings.keys().copied().collect::<BTreeSet<_>>()!=c.affected{return None;}
    let mut coords=BTreeMap::new();let mut keys=BTreeMap::new();
    let mut register=|p:Cell,key:CellKey|p.0<c.extent.0&&p.1<c.extent.1
        &&coords.insert(p,key).is_none_or(|old|old==key)&&keys.insert(key,p).is_none_or(|old|old==p);
    if !register(c.survey.source,c.source_cell)||!register(c.survey.destination,c.destination_cell)
        ||c.survey.target_cell.0>=c.extent.0||c.survey.target_cell.1>=c.extent.1{return None;}
    let mut members=BTreeMap::new();
    let mut origin_cells=BTreeSet::new();let mut origins=BTreeSet::new();
    for (&a,m) in &c.survey.members{
        let s=c.source_members.get(&a)?;let landing=c.landings.get(&a)?;
        let own=w.actors.get(&a)?;
        let contact=CombatFrame::current(w)?.contact(a,r.target)?;
        if a==r.pair.source||a.session!=r.pair.source.session
            ||own.xy!=Some(xy(m.origin))||!own.movement.known().is_some_and(|m|m.contains(&Mode::Native))
            ||!yes(&s.eligible)||!yes(&s.mechanical_ground)||!yes(&s.cargo_free)||!no(&s.manual)||!no(&s.warping)
            ||s.native_destination.known()!=Some(&None)||s.native_target.known()!=Some(&None)
            ||CombatFrame::current(w)?.actors.get(&a)?.native_target.known().is_some_and(|d|d.is_some())
            ||![&landing.visible,&landing.playfield,&landing.walkable,&landing.connected,&landing.control_safe].iter().all(|v|yes(v))
            ||!register(m.origin,m.native_origin)||!register(m.landing,m.native_landing)
            ||!yes(&contact.compatible)||!origins.insert(m.origin)||!origin_cells.insert(m.native_origin)
            ||m.native_origin==m.native_landing||m.origin==m.landing{return None;}
        members.insert(a,MemberPlan{origin:m.origin,landing:m.landing,origin_cell:m.native_origin,landing_cell:m.native_landing});
    }
    let score=chrono::score(w,&c.survey)?;
    if score<r.min_score.max(1){return None;}
    Some((Formation{source:c.survey.source,destination:c.survey.destination,target_xy:c.survey.target_cell,members},score))
}
fn effect(w:&World,a:LaunchAttempt)->Option<Effect>{
    let mut rows=current(w)?.receipts.iter().filter(|r|r.attempt==a&&r.observed_at>a.tick&&r.observed_at<=w.tick);
    // A later positive native termination supersedes earlier phase
    // acknowledgements; contradictory evidence at the latest time blocks.
    let latest=rows.clone().map(|r|r.observed_at).max()?;
    let first=rows.find(|r|r.observed_at==latest)?.effect;
    if rows.any(|r|r.observed_at==latest&&r.effect!=first){None}else{Some(first)}
}
fn cleared(w:&World,pair:Pair,a:LaunchAttempt)->bool{
    let Some(f)=current(w)else{return false;};
    let no_selection=f.offers.get(&pair).is_none_or(|o|o.selected.known()==Some(&None));
    no_selection&&effect(w,a)==Some(Effect::Cleared)
}
fn source_no_effect(w:&World,pair:Pair,a:LaunchAttempt)->bool{
    current(w).and_then(|f|f.offers.get(&pair)).is_some_and(|o|o.selected.known()==Some(&None))
        &&effect(w,a)==Some(Effect::NoEffect)
}
fn arrived(w:&World,op:&Operation,a:ActorId,attempt:LaunchAttempt)->bool{
    let Some(f)=current(w)else{return false;};
    let Some(m)=op.formation.members.get(&a)else{return false;};
    let Some(s)=f.arrival_state.get(&a)else{return false;};
    if !no(&s.warping)||!yes(&s.eligible)||s.native_attack_target.known()!=Some(&None)
        ||CombatFrame::current(w).and_then(|c|c.actors.get(&a)).and_then(|c|c.native_target.known()).is_some_and(|d|d.is_some())
        ||!w.actors.get(&a).is_some_and(|u|u.position.known()==Some(&m.landing_cell)&&u.xy==Some(xy(m.landing))){return false;}
    let mut receipts=f.arrivals.iter().filter(|r|r.attempt==attempt&&r.actor==a&&r.observed_at>attempt.tick&&r.observed_at<=w.tick);
    let Some(r)=receipts.next()else{return false;};
    r.origin==m.origin_cell&&r.landing==m.landing_cell&&!receipts.any(|other|other.origin!=r.origin||other.landing!=r.landing)
}
fn cancel_leases(op:&Operation,l2:&mut Coordinator<Goal>){
    l2.cancel(op.source_task);
    for &t in op.assignments.values(){l2.cancel(t);}
}
#[derive(Default)]
pub(crate) struct Book{ops:BTreeMap<TaskId,Operation>}
impl Book{
    pub(crate) fn active_count(&self)->usize{self.ops.values().filter(|o|o.active()).count()}
    pub(crate) fn get(&self,id:TaskId)->Option<&Operation>{self.ops.get(&id)}
    pub(crate) fn active(&self)->impl Iterator<Item=&Operation>{self.ops.values().filter(|o|o.active())}
    pub(crate) fn reserved(&self,a:ActorId)->bool{self.active().any(|o|o.holds(a))}
    pub(crate) fn reserved_actors(&self)->BTreeSet<ActorId>{self.active().flat_map(|o|
        std::iter::once(o.request.pair.source).chain(o.assignments.keys().copied())).collect()}
    pub(crate) fn register(&mut self,op:Operation){
        self.ops.insert(op.id,op);
        while self.ops.len()>MAX_HISTORY{
            let Some(id)=self.ops.iter().find(|(_,o)|!o.active()).map(|(&id,_)|id)else{break;};
            self.ops.remove(&id);
        }
    }
    pub(crate) fn cancel_task(&mut self,id:TaskId,l2:&mut Coordinator<Goal>)->bool{
        let Some(op)=self.ops.values_mut().find(|o|o.has_task(id))else{return false;};
        op.stopped=true;cancel_leases(op,l2);
        if op.source_attempt.is_none(){op.stage=Stage::Aborted;}
        true
    }
    pub(crate) fn cancel_all(&mut self,l2:&mut Coordinator<Goal>){
        for op in self.ops.values_mut().filter(|o|o.active()){
            op.stopped=true;cancel_leases(op,l2);
            if op.source_attempt.is_none(){op.stage=Stage::Aborted;}
        }
    }
    /// Authority is reconciled even on duplicate frames. A stopped in-flight
    /// native sequence stays quarantined until a correlated positive clear.
    pub(crate) fn revoke(&mut self,w:&World,l2:&mut Coordinator<Goal>){
        for op in self.ops.values_mut().filter(|o|o.active()){
            if !l2.permits(op.source_task,op.request.pair.source,Domain::Abilities,&w.authority,w.tick)
                ||op.assignments.iter().any(|(&a,&t)|!l2.permits(t,a,Domain::Forces,&w.authority,w.tick)){
                op.stopped=true;cancel_leases(op,l2);
                if op.source_attempt.is_none(){op.stage=Stage::Aborted;}
            }
        }
    }
    pub(crate) fn drive(&mut self,w:&World,l2:&mut Coordinator<Goal>,gateway:&mut Gateway<Action>,
        sink:&mut impl CommandSink<Action>,remaining:&mut usize,permitted:&BTreeSet<TaskId>,
        strict_micro:&BTreeSet<TaskId>,strict_native:&BTreeSet<TaskId>){
        self.revoke(w,l2);
        for op in self.ops.values_mut().filter(|o|o.active()){
            let r=op.request;
            if let Some(a)=op.warp_attempt{
                match effect(w,a){
                    Some(Effect::NoEffect|Effect::Cleared)=>{
                        // Clear is positive termination, not proof of attack-arrival.
                        // A NoEffect post-click can leave the original selection
                        // pending; only a native reset clears that reservation.
                        op.stopped=true;cancel_leases(op,l2);
                        if cleared(w,r.pair,a)
                            ||effect(w,a)==Some(Effect::NoEffect)&&op.source_attempt.is_some_and(|s|cleared(w,r.pair,s)){op.stage=Stage::Aborted;}
                        continue;
                    }
                    Some(Effect::Started)=>op.stage=Stage::Arriving,
                    _=>{}
                }
                if op.stage==Stage::Arriving&&!op.stopped{
                    // Recheck all actual arrivals in the same current review;
                    // no stale member can donate attack permission.
                    let confirmed=op.assignments.keys().copied().filter(|&member|arrived(w,op,member,a)).collect();
                    op.confirmed=confirmed;
                    if op.confirmed.len()==op.assignments.len()&&current(w).is_some_and(|f|
                        f.offers.get(&r.pair).is_none_or(|o|o.selected.known()==Some(&None))){
                        let ready=permitted.contains(&op.id)&&target_visible(w,r.target,op.formation.target_xy)
                            &&op.assignments.iter().all(|(&a,&id)|super::micro::permits_attack(w,a,r.target,false,strict_micro.contains(&id)).is_ok()
                                &&super::native_orders::check(w,a,&Action::Attack{target:r.target},strict_native.contains(&id))!=super::native_orders::Gate::Blocked);
                        if ready{
                            if let Some(t)=l2.task(op.source_task){l2.observe_revision(op.source_task,t.revision,Evidence::Satisfied,w.tick);}
                            op.stage=Stage::Completed;
                        }else{cancel_leases(op,l2);op.stage=Stage::Aborted;}
                        continue;
                    }
                }
                continue;
            }
            if let Some(a)=op.source_attempt{
                match effect(w,a){
                    Some(Effect::NoEffect|Effect::Cleared)=>{
                        op.stopped=true;cancel_leases(op,l2);
                        if cleared(w,r.pair,a)||source_no_effect(w,r.pair,a){op.stage=Stage::Aborted;}
                        continue;
                    }
                    Some(Effect::Selected)=>op.stage=Stage::Selected,
                    _=>{}
                }
            }
            if op.stopped{continue;}
            // Waiting does not count as member progress or consume attempt
            // budget. Finite task/no-progress limits still apply.
            for &id in op.assignments.values(){l2.observe(id,Evidence::Unknown,w.tick);}
            l2.observe(op.source_task,Evidence::Pending,w.tick);
            if !l2.permits(op.source_task,r.pair.source,Domain::Abilities,&w.authority,w.tick)
                ||op.assignments.iter().any(|(&a,&id)|!l2.permits(id,a,Domain::Forces,&w.authority,w.tick)){
                op.stopped=true;cancel_leases(op,l2);
                if op.source_attempt.is_none(){op.stage=Stage::Aborted;}
                continue;
            }
            if *remaining==0||!permitted.contains(&op.id){continue;}
            let selected=match op.stage{Stage::Selecting=>None,Stage::Selected=>op.source_attempt,_=>continue};
            if !candidate(w,&r,selected).is_some_and(|(p,_)|p==op.formation){continue;}
            // Strict common native/ordinary safety is checked again at both clicks.
            if op.assignments.iter().any(|(&a,&id)|super::micro::permits_attack(w,a,r.target,false,strict_micro.contains(&id)).is_err()
                ||super::native_orders::check(w,a,&Action::Attack{target:r.target},strict_native.contains(&id))==super::native_orders::Gate::Blocked){continue;}
            if selected.is_some(){
                // Replace only the exact active source lease with the exact
                // partner Launch task. No two active source leases.
                if !l2.task(op.source_task).is_some_and(|t|matches!(&t.spec.goal,Goal::Launch{ability,target}
                    if *ability==r.pair.warp&&*target==r.destination_cell)){
                    let old=op.source_task;
                    let spec=TaskSpec{actor:r.pair.source,domain:Domain::Abilities,
                        goal:Goal::Launch{ability:r.pair.warp,target:r.destination_cell},claims:vec![],
                        deadline:r.deadline,no_progress_limit:r.no_progress_limit};
                    let Ok(ids)=l2.assign_replacing(vec![spec],&BTreeSet::from([old]),&w.authority,w.tick)else{continue;};
                    op.source_task=ids[0];
                }
            }
            let (ability,target)=if selected.is_some(){(r.pair.warp,r.destination_cell)}else{(r.pair.select,r.source_cell)};
            let Some(t)=l2.task(op.source_task)else{continue;};
            let attempt=LaunchAttempt{source:r.pair.source,ability,target,task:t.id,revision:t.revision,tick:w.tick};
            let result=gateway.submit(l2,&w.authority,w.tick,Proposal{task:t.id,revision:t.revision,actor:r.pair.source,
                domain:Domain::Abilities,action:Action::Launch{attempt}},sink);
            if matches!(result,Submit::Submitted|Submit::Rejected){
                *remaining-=1;
                if selected.is_some(){op.warp_attempt=Some(attempt);op.stage=Stage::WarpPending;}
                else{op.source_attempt=Some(attempt);op.stage=Stage::SourcePending;}
            }
        }
    }
}
