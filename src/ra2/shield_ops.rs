//! Correlated Curtain assault: launch acceptance is not protection.
//! Each real actor retains its own finite attack/exit budget and lease.
use crate::core::{ActorId,Domain,Fact,TaskId,Tick};
use super::{ability::{AbilityDecision,AbilityId,LaunchAttempt},combat::{CombatFrame,TargetPresence},
    l0::{shield,site_risk::Cell},world::{CellKey,Mode,World}};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_OPERATIONS:usize=32;
pub const MAX_MEMBERS:usize=128;
pub const RECEIPT_LIMIT:Tick=90;
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct Key{pub source:ActorId,pub ability:AbilityId,pub target:ActorId}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Home{pub cell:CellKey,pub xy:Cell}
#[derive(Clone,Debug)]
pub struct Request{
    pub launch:AbilityDecision,pub target:ActorId,pub homes:BTreeMap<ActorId,Home>,
    pub deadline:Tick,pub no_progress_limit:Tick,
}
impl Request{pub fn key(&self)->Key{Key{source:self.launch.source,ability:self.launch.ability,target:self.target}}}
#[derive(Clone,Debug)]
pub struct Retreat{
    pub home:Home,pub reachable:Fact<bool>,pub safe_leg:Fact<bool>,pub safe_destination:Fact<bool>,
    pub native_move_target:Fact<Option<CellKey>>,
}
#[derive(Clone,Debug)]
pub struct Member{
    pub origin:CellKey,pub eligible:Fact<bool>,pub protection:Fact<Tick>,pub output:Fact<u64>,
    pub approach:Fact<Tick>,pub withdrawal:Fact<Tick>,pub protected_attack:Fact<bool>,
    pub native_attack_target:Fact<Option<ActorId>>,pub retreat:Option<Retreat>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ProtectionReceipt{
    pub attempt:LaunchAttempt,pub actor:ActorId,pub observed_at:Tick,pub prior:Tick,pub granted:Tick,
}
#[derive(Clone,Debug)]
pub struct Frame{
    pub observed_at:Tick,pub duration:Fact<Tick>,pub target_xy:Fact<Cell>,
    pub members:BTreeMap<ActorId,Member>,pub receipts:Vec<ProtectionReceipt>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Stage{Waiting,Striking,Withdrawing}
#[derive(Clone,Debug)]
pub struct Operation{
    pub id:TaskId,pub request:Request,pub assignments:BTreeMap<ActorId,TaskId>,
    pub stage:Stage,pub attempt:Option<LaunchAttempt>,pub confirmed:BTreeSet<ActorId>,
}
fn yes(f:&Fact<bool>)->bool{f.known()==Some(&true)}
pub fn current(w:&World,key:Key)->Option<&Frame>{
    if w.graph.is_some()||w.shield_ops.len()>MAX_OPERATIONS{return None;}
    w.shield_ops.get(&key).filter(|f|f.observed_at==w.tick&&f.members.len()<=MAX_MEMBERS
        &&f.receipts.len()<=2*MAX_MEMBERS)
}
fn member(w:&World,key:Key,a:ActorId)->Option<&Member>{
    let m=current(w,key)?.members.get(&a)?;
    let own=w.actors.get(&a)?;
    if a==key.source||a==key.target||a.session!=key.source.session||a.session!=key.target.session
        ||!w.authority.permits(a,Domain::Forces)||own.position.known()!=Some(&m.origin)
        ||own.xy.is_none()||!own.movement.known().is_some_and(|v|v.contains(&Mode::Native))
        ||!yes(&m.eligible){return None;}
    Some(m)
}
pub fn retreat_admitted(w:&World,key:Key,a:ActorId,home:Home)->bool{
    member(w,key,a).and_then(|m|m.retreat.as_ref()).is_some_and(|r|r.home==home
        &&yes(&r.reachable)&&yes(&r.safe_leg)&&yes(&r.safe_destination))
}
pub fn returned(w:&World,key:Key,a:ActorId,home:Home)->bool{
    member(w,key,a).is_some_and(|m|m.origin==home.cell&&m.native_attack_target.known()==Some(&None)
        &&w.actors.get(&a).and_then(|u|u.xy)==Some((i32::from(home.xy.0),i32::from(home.xy.1))))
}
pub fn native_move_lost(w:&World,key:Key,a:ActorId,home:Home)->bool{
    member(w,key,a).and_then(|m|m.retreat.as_ref()).filter(|r|r.home==home)
        .and_then(|r|r.native_move_target.known()).is_some_and(|d|*d!=Some(home.cell))
}
fn target_hp(w:&World,key:Key)->Option<i32>{
    let f=current(w,key)?;
    let xy=*f.target_xy.known()?;
    match CombatFrame::current(w)?.targets.get(&key.target)?{
        TargetPresence::Hostile{xy:p,health} if *p==(i32::from(xy.0),i32::from(xy.1))=>
            health.known().copied().filter(|&h|h>0),
        _=>None,
    }
}
/// No inferred damage, duration, target position or native return path.
/// All named members must fit the conservative discounted shared finish.
pub fn feasible(w:&World,r:&Request,preparing:bool,strict:&BTreeSet<ActorId>)->bool{
    if r.homes.len()<2||r.homes.len()>MAX_MEMBERS||r.target==r.launch.source
        ||r.deadline<=w.tick||r.launch.deadline>r.deadline||r.no_progress_limit==0{return false;}
    let key=r.key();
    let Some(hp)=target_hp(w,key)else{return false;};
    let Some(f)=current(w,key)else{return false;};
    let mut budget=BTreeMap::new();
    for (&a,&home) in &r.homes{
        let Some(m)=member(w,key,a)else{return false;};
        let (Some(&prior),Some(&output),Some(&approach),Some(&withdrawal))=
            (m.protection.known(),m.output.known(),m.approach.known(),m.withdrawal.known())else{return false;};
        let Some(contact)=CombatFrame::current(w).and_then(|c|c.contact(a,r.target))else{return false;};
        if output==0||!yes(&m.protected_attack)||!yes(&contact.compatible)||contact.in_range.known().is_none()
            ||!retreat_admitted(w,key,a,home)||super::micro::permits_attack(w,a,r.target,false,strict.contains(&a)).is_err(){
            return false;
        }
        let remaining=if preparing{
            if prior!=0||m.native_attack_target.known()!=Some(&None){return false;}
            let Some(&d)=f.duration.known()else{return false;};d
        }else{prior};
        budget.insert(a,(output,remaining,approach.saturating_add(withdrawal).saturating_add(90)));
    }
    shield::sustainable_shield_group(hp,budget).len()==r.homes.len()
}
/// Exact launch, exact lifetime, later observation, positive new duration,
/// and actual current remaining duration. Conflicting receipts are unknown.
pub fn confirms(w:&World,key:Key,a:ActorId,attempt:LaunchAttempt)->bool{
    if (attempt.source,attempt.ability)!=(key.source,key.ability)||w.tick.saturating_sub(attempt.tick)>RECEIPT_LIMIT{return false;}
    let Some(m)=member(w,key,a)else{return false;};
    let Some(&remaining)=m.protection.known()else{return false;};
    let Some(f)=current(w,key)else{return false;};
    let mut rows=f.receipts.iter().filter(|r|r.attempt==attempt&&r.actor==a
        &&r.observed_at>attempt.tick&&r.observed_at<=w.tick);
    let Some(r)=rows.next()else{return false;};
    r.prior==0&&remaining>0&&remaining<=r.granted&&!rows.any(|other|other!=r)
}
