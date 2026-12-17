//! Regional production selection adapted from legacy regional_production.rs.
//! Does not toggle native primary factories or redirect a paid product.
use crate::core::{ActorId,Fact,Tick};
use super::{production::{ProductionDecision,FactoryChoice,ProductType,eligible},world::World};
use std::collections::BTreeMap;
pub const MIN_SAVING:i32=8;
pub const CHANGE_TERM:Tick=450;
pub const RESULT_WINDOW:Tick=90;
pub fn materially_better(current:Option<i32>,candidate:i32)->bool{
    current.is_none_or(|old|candidate.saturating_add(MIN_SAVING)<old)
}
#[derive(Clone,Debug)]
pub struct RouteFacts {
    pub reachable:Fact<bool>,
    pub safe_exit:Fact<bool>,
    pub distance:Fact<i32>,
}
#[derive(Clone,Debug)]
pub struct RegionalSurvey {
    pub observed_at:Tick,
    pub product:ProductType,
    pub target:ActorId,
    pub current:ActorId,
    /// Positive proof that the native writer can select this producer.
    pub selectable:BTreeMap<ActorId,Fact<bool>>,
    pub routes:BTreeMap<ActorId,RouteFacts>,
}
/// Returns a proposed factory only within the explicit decision population.
/// A close tie preserves the current producer. Unknown routes are not
/// treated as unreachable, so cannot justify an optional switch.
pub fn recommend(w:&World,d:&ProductionDecision,s:&RegionalSurvey)->Option<ActorId>{
    if s.observed_at!=w.tick||s.product!=d.product{return None;}
    let ids=eligible(d,w);
    let route=|id:ActorId|->Option<i32>{
        let r=s.routes.get(&id)?;
        if r.reachable.known()!=Some(&true)||r.safe_exit.known()!=Some(&true){return None;}
        r.distance.known().copied().filter(|v|*v>=0)
    };
    if let FactoryChoice::Fixed(id)=&d.factory{
        return (ids.contains(id)&&route(*id).is_some()).then_some(*id);
    }
    let current=route(s.current).filter(|_|ids.contains(&s.current));
    let known_unreachable=s.routes.get(&s.current).is_some_and(|r|
        r.reachable.known()==Some(&false)||r.safe_exit.known()==Some(&false));
    let best=ids.into_iter().filter(|id|s.selectable.get(id).and_then(Fact::known)==Some(&true))
        .filter_map(|id|Some((route(id)?,id))).min();
    if let Some((distance,id))=best{
        if id==s.current{return Some(id);}
        if (current.is_some()||known_unreachable)&&materially_better(current,distance){return Some(id);}
    }
    current.map(|_|s.current)
}
/// Explicit L1 choice, before accepting an order. Never mutates an existing
/// production order or silently switches its fixed factory.
pub fn select(w:&World,mut d:ProductionDecision,s:&RegionalSurvey)->Option<ProductionDecision>{
    let id=recommend(w,&d,s)?;
    d.factory=FactoryChoice::Fixed(id);
    Some(d)
}

/// Explicit L1 request for the actual missing strength of an existing front.
/// No new native Primary command: the host must positively support exact
/// producer selection through the existing Produce mechanism.
#[derive(Clone,Debug)]
pub struct ReinforcementFrame{
    pub survey:RegionalSurvey,
    pub target_xy:(u16,u16),
    pub native_pending:Fact<bool>,
    pub primary_pending:Fact<bool>,
    pub peaceful:Fact<bool>,
    pub direct_compatible:Fact<bool>,
    /// Same actual native primary group as current, interpreted by host.
    pub same_group:BTreeMap<ActorId,Fact<bool>>,
}
use crate::core::TaskId;
use super::{census::{self,Census,CensusFrame,LineKind,Slot,Presence},combat::CombatFrame,
    production::{DecisionId,LineId,ProductionBook,ProductionState,PauseReason},economy::{EconomicFrame,DeliveryKind}};
pub const MAX_ROUTES:usize=128;
pub const ROUTE_WINDOW:Tick=450;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct DeliveryRoute{
    pub decision:DecisionId,pub front:TaskId,pub target:ActorId,pub factory:ActorId,
    pub product:ProductType,pub until:Tick,pub actor:Option<ActorId>,pub epoch:u64,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct RegionalPlan{
    pub decision:ProductionDecision,pub line:LineId,pub front:TaskId,pub target:ActorId,
    pub alternative:bool,
}
#[derive(Default)]
pub(crate) struct Director{
    scope:Option<(u64,u64)>,last:Option<Tick>,
    cooldown:BTreeMap<LineId,Tick>,
    routes:BTreeMap<DecisionId,DeliveryRoute>,
}
impl Director{
    pub(crate) fn reset(&mut self){*self=Self::default();}
    pub(crate) fn scope(&mut self,w:&World,session:u64){
        let scope=(session,w.authority.epoch);
        if self.scope!=Some(scope)||self.last.is_some_and(|at|w.tick<at){self.reset();self.scope=Some(scope);}
        self.last=Some(w.tick);self.cooldown.retain(|_,until|w.tick<*until);
    }
    pub(crate) fn route(&self,id:DecisionId)->Option<&DeliveryRoute>{self.routes.get(&id)}
    pub(crate) fn consume(&mut self,id:DecisionId){self.routes.remove(&id);}
    pub(crate) fn cancel_front(&mut self,id:TaskId){self.routes.retain(|_,r|r.front!=id);}
    pub(crate) fn reconcile(&mut self,w:&World,book:&ProductionBook){
        if self.scope.is_some_and(|(_,epoch)|epoch!=w.authority.epoch)||self.last.is_some_and(|at|w.tick<at){
            self.reset();return;
        }
        self.routes.retain(|&id,r|{
            if w.tick>=r.until{return false;}
            let Some(o)=book.get(id)else{return false;};
            if matches!(o.state,ProductionState::Cancelled|ProductionState::Paused(PauseReason::NoEffect))
                ||o.decision.product!=r.product||o.decision.factory!=FactoryChoice::Fixed(r.factory){return false;}
            if o.state==ProductionState::Completed{
                if o.delivered.len()!=1||o.factory!=Some(r.factory){return false;}
                let Some(&a)=o.delivered.iter().next()else{return false;};
                if a.session!=r.target.session||a==r.factory||r.actor.is_some_and(|old|old!=a){return false;}
                r.actor=Some(a);
            }
            true
        });
    }
    pub(crate) fn propose(&self,w:&World,raw:&CensusFrame,c:&Census,front:TaskId,
        mut d:ProductionDecision,f:&ReinforcementFrame,unavailable:&std::collections::BTreeSet<ActorId>)->Option<RegionalPlan>{
        let s=&f.survey;
        if self.routes.len()>=MAX_ROUTES||self.routes.values().any(|r|r.front==front)
            ||s.observed_at!=w.tick||c.observed_at!=w.tick||raw.session!=c.session
            ||d.product!=s.product||d.quantity!=1||d.id.0==0||d.deadline<=w.tick||d.no_progress_limit==0
            ||d.reserve_credits<0||s.target.session!=c.session||s.current.session!=c.session
            ||s.selectable.len()>census::MAX_OWN||s.routes.len()>census::MAX_OWN||f.same_group.len()>census::MAX_OWN
            ||f.native_pending.known()!=Some(&false)||f.primary_pending.known()!=Some(&false)
            ||f.peaceful.known()!=Some(&true)||f.direct_compatible.known()!=Some(&true)
        {return None;}
        let xy=CombatFrame::current(w)?.hostile_xy(s.target)?;
        if (i32::from(f.target_xy.0),i32::from(f.target_xy.1))!=xy{return None;}
        let t=raw.types.get(&d.product)?;
        if !matches!(census::slot(t)?,Slot::Infantry|Slot::Vehicle)
            ||super::l0::roles::army(&t.rules).known()!=Some(&true)
            ||t.airborne.known()!=Some(&false)||t.irreplaceable.known()!=Some(&false){return None;}
        let e=EconomicFrame::current(w)?;
        let offer=e.products.get(&d.product)?;
        if offer.kind!=DeliveryKind::Unit||offer.delivery_supported.known()!=Some(&true){return None;}
        let &(output,drain)=e.planned_power.known()?;
        let &power=offer.power.known()?;
        if output<0||drain<0||output<drain||power<0&&super::l0::finance::projected_power_shortfall(output,drain.saturating_add(power.saturating_neg())){return None;}
        let line=w.production.factories.get(&s.current)?.line;
        let l=raw.lines.get(&line)?;
        if !matches!(l.kind,LineKind::Infantry|LineKind::Vehicle)||l.busy()!=Some(false){return None;}
        let eligible_ids=eligible(&d,w);
        let ids:std::collections::BTreeSet<_>=eligible_ids.into_iter().filter(|a|{
            !unavailable.contains(a)&&a.session==c.session
                &&c.units.get(a).is_some_and(|u|u.slot==Slot::Building&&matches!(u.presence,Presence::Field(_))&&u.health_permille>=500)
                &&raw.own.get(a).is_some_and(|u|u.hand_owned.known()==Some(&false)&&u.orderable.known()==Some(&true)
                    &&u.in_service.known()==Some(&false))
                &&w.production.factories.get(a).is_some_and(|fac|fac.line==line&&fac.idle.known()==Some(&true))
                &&(*a==s.current||s.selectable.get(a).and_then(Fact::known)==Some(&true)
                    &&f.same_group.get(a).and_then(Fact::known)==Some(&true)
                    &&!self.cooldown.get(&line).is_some_and(|&until|w.tick<until))
        }).collect();
        if !ids.contains(&s.current){return None;} // no unverified current baseline
        d.factory=match &d.factory{
            FactoryChoice::Fixed(a) if ids.contains(a)=>FactoryChoice::Fixed(*a),
            FactoryChoice::Fixed(_)=>return None,
            FactoryChoice::Delegated(_)=>FactoryChoice::Delegated(ids),
        };
        let chosen=recommend(w,&d,s)?;
        // Positive exact native selection proof even on the baseline.
        if s.selectable.get(&chosen).and_then(Fact::known)!=Some(&true){return None;}
        d.factory=FactoryChoice::Fixed(chosen);
        Some(RegionalPlan{decision:d,line,front,target:s.target,alternative:chosen!=s.current})
    }
    pub(crate) fn record(&mut self,w:&World,p:&RegionalPlan){
        let FactoryChoice::Fixed(factory)=&p.decision.factory else{return;};
        if p.alternative{self.cooldown.insert(p.line,w.tick.saturating_add(CHANGE_TERM));}
        self.routes.insert(p.decision.id,DeliveryRoute{decision:p.decision.id,front:p.front,target:p.target,
            factory:*factory,product:p.decision.product,until:p.decision.deadline.min(w.tick.saturating_add(ROUTE_WINDOW)),
            actor:None,epoch:w.authority.epoch});
    }
}
