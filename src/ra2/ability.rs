//! Explicit L1 area ability decision and L2 correlated execution.
use crate::core::*;
use super::{world::{World,Goal,Action,CellKey},l0::super_area::{AreaSurvey,candidates},super_ops::{self,AreaKind}};
use std::collections::{BTreeMap,BTreeSet};
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct AbilityId(pub u64);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct LaunchAttempt {
    pub source:ActorId,pub ability:AbilityId,pub target:CellKey,
    pub task:TaskId,pub revision:u64,pub tick:Tick,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum LaunchEffect { Applied, NoEffect }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct LaunchReceipt {
    pub attempt:LaunchAttempt,pub observed_at:Tick,pub effect:LaunchEffect,
}
#[derive(Clone,Debug)]
pub struct AbilityOffer {
    pub ready:Fact<bool>,
    pub area:AreaSurvey,
}
#[derive(Clone,Debug)]
pub struct AbilityFrame {
    pub observed_at:Tick,
    pub offers:BTreeMap<(ActorId,AbilityId),AbilityOffer>,
    pub receipts:Vec<LaunchReceipt>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct AbilityDecision {
    pub source:ActorId,pub ability:AbilityId,pub target:CellKey,
    pub min_net:i64,pub deadline:Tick,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum LaunchState { Waiting, Pending(LaunchAttempt), Settled(LaunchEffect), Abandoned }
#[derive(Clone,Debug)]
pub(crate) enum LaunchPolicy{Generic,Typed(AreaKind),PreparedCurtain(BTreeSet<ActorId>)}
#[derive(Clone,Debug)]
pub struct LaunchJob {pub decision:AbilityDecision,pub task:TaskId,pub state:LaunchState,pub(crate) policy:LaunchPolicy}
#[derive(Default)]
pub struct AbilityBook {jobs:BTreeMap<TaskId,LaunchJob>}
impl AbilityBook {
    pub fn reserved_sources(&self)->BTreeSet<ActorId>{self.jobs.values().filter(|j|matches!(j.state,LaunchState::Waiting|LaunchState::Pending(_))).map(|j|j.decision.source).collect()}
    pub fn reserved(&self,source:ActorId)->bool{
        self.jobs.values().any(|j|j.decision.source==source&&matches!(j.state,LaunchState::Waiting|LaunchState::Pending(_)))
    }
    pub fn abandon_waiting(&mut self){for j in self.jobs.values_mut(){if j.state==LaunchState::Waiting{j.state=LaunchState::Abandoned;}}}
    pub fn job(&self,id:TaskId)->Option<&LaunchJob>{self.jobs.get(&id)}
    pub(crate) fn valid(w:&World,f:&AbilityFrame,d:AbilityDecision,policy:&LaunchPolicy,
        protected:&BTreeSet<ActorId>)->bool{
        if f.observed_at!=w.tick||w.tick>=d.deadline||!w.authority.permits(d.source,Domain::Abilities){return false;}
        if super::chrono_ops::typed_ability(w,d.source,d.ability){return false;}
        match policy{
            LaunchPolicy::Generic=>w.super_area.as_ref().is_none_or(|f|!f.offers.contains_key(&(d.source,d.ability)))
                &&f.offers.get(&(d.source,d.ability)).is_some_and(|o|o.ready.known()==Some(&true)
                    &&candidates(w.tick,&o.area,d.min_net).iter().any(|(c,_)|*c==d.target)),
            LaunchPolicy::Typed(kind)=>super_ops::ranked(w,d.source,d.ability,*kind,protected,&BTreeSet::new(),d.min_net)
                .iter().any(|v|v.key==d.target),
            LaunchPolicy::PreparedCurtain(members)=>super_ops::covers_prepared(w,d.source,d.ability,d.target,members)
                &&super_ops::ranked(w,d.source,d.ability,AreaKind::Curtain,protected,members,d.min_net)
                    .iter().any(|v|v.key==d.target),
        }
    }
    pub fn plan(&mut self,w:&World,f:&AbilityFrame,d:AbilityDecision,l2:&mut Coordinator<Goal>)
        ->Result<TaskId,AssignError>{
        self.plan_policy(w,f,d,LaunchPolicy::Generic,&BTreeSet::new(),l2)
    }
    pub(crate) fn plan_policy(&mut self,w:&World,f:&AbilityFrame,d:AbilityDecision,
        policy:LaunchPolicy,protected:&BTreeSet<ActorId>,l2:&mut Coordinator<Goal>)->Result<TaskId,AssignError>{
        if self.reserved(d.source)||!Self::valid(w,f,d,&policy,protected){return Err(AssignError::Unauthorized);}
        let task=l2.assign(TaskSpec{actor:d.source,domain:Domain::Abilities,
            goal:Goal::Launch{ability:d.ability,target:d.target},claims:vec![],
            deadline:d.deadline,no_progress_limit:600},&w.authority,w.tick)?;
        self.register(task,d,policy);
        Ok(task)
    }
    /// Caller owns a single successful L2 batch reservation of launch source
    /// and all members. This registration cannot create a second lease.
    pub(crate) fn register(&mut self,task:TaskId,d:AbilityDecision,policy:LaunchPolicy){
        self.jobs.insert(task,LaunchJob{decision:d,task,state:LaunchState::Waiting,policy});
    }
    pub fn drive(&mut self,w:&World,f:Option<&AbilityFrame>,l2:&mut Coordinator<Goal>,
        gateway:&mut Gateway<Action>,sink:&mut impl CommandSink<Action>,remaining:&mut usize,
        protected:&BTreeSet<ActorId>,prepared_allowed:&BTreeSet<TaskId>){
        for j in self.jobs.values_mut(){
            match j.state{
                LaunchState::Pending(a)=>{
                    let Some(f)=f.filter(|f|f.observed_at==w.tick) else{continue;};
                    let mut effects=f.receipts.iter().filter(|r|r.attempt==a&&r.observed_at>a.tick&&r.observed_at<=w.tick).map(|r|r.effect);
                    let Some(effect)=effects.next() else{continue;};
                    if effects.any(|e|e!=effect){continue;}
                    j.state=LaunchState::Settled(effect);
                    match effect{
                        LaunchEffect::Applied=>l2.observe_revision(j.task,a.revision,Evidence::Satisfied,w.tick),
                        LaunchEffect::NoEffect=>l2.pause(j.task,EndReason::Impossible),
                    }
                }
                LaunchState::Waiting=>{
                    let Some(t)=l2.task(j.task).filter(|t|t.state.active()) else{
                        j.state=LaunchState::Abandoned;continue;
                    };
                    let Some(f)=f else{l2.observe(j.task,Evidence::Unknown,w.tick);continue;};
                    if matches!(&j.policy,LaunchPolicy::PreparedCurtain(_))&&!prepared_allowed.contains(&j.task){
                        l2.observe(j.task,Evidence::Unknown,w.tick);continue;
                    }
                    if !Self::valid(w,f,j.decision,&j.policy,protected)||*remaining==0{
                        l2.observe(j.task,Evidence::Pending,w.tick);continue;
                    }
                    let a=LaunchAttempt{source:j.decision.source,ability:j.decision.ability,target:j.decision.target,
                        task:j.task,revision:t.revision,tick:w.tick};
                    let result=gateway.submit(l2,&w.authority,w.tick,Proposal{task:j.task,revision:a.revision,
                        actor:a.source,domain:Domain::Abilities,action:Action::Launch{attempt:a}},sink);
                    if matches!(result,Submit::Submitted|Submit::Rejected){
                        j.state=LaunchState::Pending(a);*remaining-=1;
                    }
                }
                _=>{}
            }
        }
    }
}
