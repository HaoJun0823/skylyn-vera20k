//! Capture access and ownership evidence. A wall overlay is not an entity.
//! Native ownership change is goal satisfaction, not proof of AI credit.
use crate::core::*;
use super::world::*;
use std::collections::BTreeMap;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Ownership { Hostile, Own, Other, Destroyed }
#[derive(Clone,Debug)]
pub struct Entrance {
    pub cell:CellKey,
    pub xy:(i32,i32),
    pub reachable:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct CaptureAccess {
    pub supported:Fact<bool>,
    pub ready:Fact<bool>,
    pub entrances:Vec<Entrance>,
}
#[derive(Clone,Debug)]
pub struct CaptureFrame {
    pub observed_at:Tick,
    pub ownership:BTreeMap<ActorId,Ownership>,
    pub access:BTreeMap<(ActorId,ActorId),CaptureAccess>,
}
fn frame(w:&World)->Option<&CaptureFrame>{
    w.capture.as_ref().filter(|f|f.observed_at==w.tick)
}
pub fn eligible(w:&World,a:ActorId,t:ActorId)->bool{
    a!=t && a.session==t.session && w.authority.permits(a,Domain::Forces)
        && w.actors.get(&a).is_some_and(|u|u.position.known().is_some())
        && frame(w).is_some_and(|f|f.ownership.get(&t)==Some(&Ownership::Hostile)
            && f.access.get(&(a,t)).is_some_and(|x|x.supported.known()==Some(&true)))
}
pub(crate) fn choose(w:&World,a:ActorId,t:ActorId)->ActorOutput<LocalIntent>{
    if !eligible(w,a,t){return ActorOutput::Need(Need::Observation);}
    let access=&frame(w).unwrap().access[&(a,t)];
    if access.ready.known()==Some(&true){
        return ActorOutput::Step(LocalIntent::Capture{target:t});
    }
    let Some(xy)=w.actors.get(&a).and_then(|u|u.xy) else{return ActorOutput::Need(Need::Observation);};
    let best=access.entrances.iter().filter(|e|e.reachable.known()==Some(&true))
        .min_by_key(|e|(super::l0::distance(xy,e.xy),e.cell));
    match best {
        Some(e) if w.actors[&a].position.known()==Some(&e.cell)=>ActorOutput::Wait,
        Some(e)=>ActorOutput::Step(LocalIntent::Travel{to:e.cell,mode:Mode::Native}),
        None=>ActorOutput::Need(Need::RouteSupport),
    }
}
pub(crate) fn evidence(w:&World,t:ActorId)->Evidence{
    match frame(w).and_then(|f|f.ownership.get(&t)){
        Some(Ownership::Own)=>Evidence::Satisfied,
        Some(Ownership::Destroyed|Ownership::Other)=>Evidence::Impossible,
        Some(Ownership::Hostile)=>Evidence::Pending,
        None=>Evidence::Unknown,
    }
}
/// Original capture_access.rs footprint distance, for overlay assessment.
pub fn footprint_distance(origin:(u16,u16),size:(u16,u16),point:(u16,u16))->i32 {
    let x=i32::from(point.0);let y=i32::from(point.1);
    let ox=i32::from(origin.0);let oy=i32::from(origin.1);
    let w=i32::from(size.0.max(1));let h=i32::from(size.1.max(1));
    (ox-x).max(x-(ox+w-1)).max(0).max((oy-y).max(y-(oy+h-1)).max(0))
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CaptureAttempt {
    pub actor:ActorId,pub target:ActorId,pub task:TaskId,pub revision:u64,pub tick:Tick,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CaptureEffect { NoEffect, OwnershipChanged }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CaptureReceipt {pub attempt:CaptureAttempt,pub observed_at:Tick,pub effect:CaptureEffect}
#[derive(Default)]
pub(crate) struct CaptureBook {pending:Vec<CaptureAttempt>}
impl CaptureBook {
    pub fn reserved(&self,a:ActorId)->bool{self.pending.iter().any(|p|p.actor==a||p.target==a)}
    pub fn pending(&self)->&[CaptureAttempt]{&self.pending}
    pub fn record(&mut self,a:CaptureAttempt){self.pending.push(a);}
    pub fn reconcile(&mut self,w:&World){
        self.pending.retain(|a|!w.capture_receipts.iter().any(|r|r.attempt==*a
            && r.observed_at>a.tick && r.observed_at<=w.tick
            && (r.effect==CaptureEffect::NoEffect || evidence(w,a.target)==Evidence::Satisfied)));
    }
}
