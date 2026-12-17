//! L2 asset recovery: exact successor identity, persistent root objective.
use crate::core::*;
use super::world::*;
use std::collections::BTreeMap;
#[derive(Clone,Debug)]
pub struct RecoveryFrame {
    pub observed_at:Tick,
    pub packable:BTreeMap<ActorId,Fact<bool>>,
    pub owned:BTreeMap<ActorId,Fact<bool>>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PackAttempt {pub yard:ActorId,pub task:TaskId,pub revision:u64,pub tick:Tick}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PackReceipt {pub attempt:PackAttempt,pub observed_at:Tick,pub successor:ActorId}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RecoveryStage {Capturing,Packing,Returning,Paused,Completed}
#[derive(Clone,Debug)]
pub struct Recovery {
    pub yard:ActorId,pub home:CellKey,pub xy:(i32,i32),pub deadline:Tick,
    pub no_progress_limit:Tick,pub epoch:u64,pub task:TaskId,
    pub screens:Vec<TaskId>,pub clearance:Option<TaskId>,pub attempt:Option<PackAttempt>,pub successor:Option<ActorId>,pub stage:RecoveryStage,
}
pub fn owned(w:&World,a:ActorId)->bool{
    w.recovery.as_ref().filter(|f|f.observed_at==w.tick)
        .and_then(|f|f.owned.get(&a)).and_then(Fact::known)==Some(&true)
}
pub fn packable(w:&World,a:ActorId)->bool{
    owned(w,a)&&w.authority.permits(a,Domain::Forces)
        &&w.recovery.as_ref().and_then(|f|f.packable.get(&a)).and_then(Fact::known)==Some(&true)
}
pub fn successor(w:&World,a:PackAttempt)->Option<ActorId>{
    let mut candidates=w.pack_receipts.iter().filter(|r|r.attempt==a
        &&r.observed_at>a.tick&&r.observed_at<=w.tick
        &&r.successor!=a.yard&&r.successor.session==a.yard.session
        &&owned(w,r.successor)).map(|r|r.successor);
    let first=candidates.next()?;
    if candidates.all(|id|id==first){Some(first)}else{None}
}
