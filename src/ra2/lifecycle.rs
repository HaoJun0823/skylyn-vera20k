//! Assist frame lifecycle from legacy assist/mod.rs: one current observation,
//! persistent directive, explicit player handoff, no second native writer.
//! Scope-only frames are useful for adapters without a complete strategic
//! census. Optional strategy is advice to L1; not autonomous recruitment.
use crate::core::{ActorId,Fact,Tick};
use super::{census::{Census,CensusFrame,Presence},combat::{CombatFrame,TargetPresence},
    economy::{EconomicFrame,Role},l0::strategy_policy::{self,Director,Objective,ObjectiveChange,Signals},
    world::World};
use std::collections::{BTreeMap,BTreeSet};

const MAX_RELEASES:usize=4096;
const MAX_ORE:usize=16384;
const MAX_THREATS:usize=4096;
#[derive(Clone,Debug)]
pub struct StrategicFacts{
    pub campaign:Fact<bool>,pub field_without_builder:Fact<bool>,
    pub alternate_income:Fact<bool>,
    pub core_at_risk:Fact<bool>,pub core_threats:BTreeSet<ActorId>,
    pub raiders:BTreeSet<ActorId>,pub complete_threats:Fact<bool>,
    /// Legal remembered ore, not a live shrouded overlay.
    pub known_ore:BTreeMap<(u16,u16),u8>,pub complete_ore:Fact<bool>,
    pub native_power_balance:Fact<i32>,pub blackout:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct Frame{
    pub observed_at:Tick,pub session:u64,pub complete_scope:Fact<bool>,
    /// Positive actual player/manual handoffs. Sticky within this grant epoch.
    pub released:BTreeSet<ActorId>,
    /// Both are required for strategic review, neither for scope-only operation.
    pub census:Option<CensusFrame>,pub strategy:Option<StrategicFacts>,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Report{
    pub observed_at:Tick,pub session:u64,pub epoch:u64,
    pub objective:Objective,pub change:Option<ObjectiveChange>,
    pub emergency:bool,pub core_at_risk:bool,pub may_expand:bool,
    pub fighting_points:i32,pub attack_members:usize,pub interrupt_savings:bool,
}
#[derive(Default)]
pub(crate) struct Lifecycle{
    engaged:bool,session:Option<u64>,epoch:Option<u64>,revoked:BTreeSet<ActorId>,
    overflow:bool,scope_ok:bool,scope_tick:Option<Tick>,review_tick:Option<Tick>,
    director:Director,report:Option<Report>,
}
impl Lifecycle{
    pub(crate) fn engaged(&self)->bool{self.engaged}
    pub(crate) fn revoked(&self)->&BTreeSet<ActorId>{&self.revoked}
    pub(crate) fn planning_allowed(&self,w:&World,a:ActorId)->bool{
        let Some(f)=w.assist.as_ref()else{return !self.engaged;};
        f.observed_at==w.tick&&f.complete_scope.known()==Some(&true)&&a.session==f.session
            &&self.session.is_none_or(|s|s==f.session)&&self.epoch.is_none_or(|e|w.authority.epoch>=e)
            &&!f.released.contains(&a)
            &&(self.epoch!=Some(w.authority.epoch)||!self.overflow&&!self.revoked.contains(&a))
    }
    pub(crate) fn prepare(&mut self,w:&World)->bool{
        self.scope_ok=false;
        let Some(f)=w.assist.as_ref()else{return !self.engaged;};
        self.engaged=true;
        if f.observed_at!=w.tick||f.complete_scope.known()!=Some(&true)||f.released.len()>MAX_RELEASES
            ||f.released.iter().any(|a|a.session!=f.session)
            ||w.authority.allowed.iter().any(|(a,_)|a.session!=f.session)
            ||w.actors.keys().any(|a|a.session!=f.session){return false;}
        // A real new native match must be represented by a fresh Controller
        // (old pending native effects and TaskIds are not reused by guessing).
        if self.session.is_some_and(|s|s!=f.session)||self.scope_tick.is_some_and(|t|w.tick<t){return false;}
        if self.epoch.is_some_and(|e|w.authority.epoch<e){return false;}
        self.session=Some(f.session);
        if self.epoch!=Some(w.authority.epoch){
            self.epoch=Some(w.authority.epoch);
            self.revoked.clear();self.overflow=false;self.review_tick=None;self.report=None;
            self.director=Director::default();
        }
        if self.revoked.union(&f.released).count()>MAX_RELEASES{self.overflow=true;}
        if self.overflow{return false;}
        self.revoked.extend(f.released.iter().copied());
        self.scope_tick=Some(w.tick);self.scope_ok=true;true
    }
    pub(crate) fn current_report(&self,w:&World)->Option<&Report>{
        self.report.as_ref().filter(|r|self.scope_ok&&r.observed_at==w.tick&&r.epoch==w.authority.epoch
            &&w.assist.as_ref().is_some_and(|f|f.observed_at==w.tick&&f.session==r.session&&f.strategy.is_some()))
    }
    pub(crate) fn reset_strategy(&mut self){
        self.director=Director::default();self.report=None;
        // Keep scope epoch/tick/revocations: cancelling tasks is not a new grant.
    }
    pub(crate) fn review(&mut self,w:&World,c:&Census,s:&StrategicFacts,attack_members:usize)->Option<&Report>{
        if self.scope_tick!=Some(w.tick)||self.session!=Some(c.session)||self.epoch!=Some(w.authority.epoch)
            ||self.review_tick==Some(w.tick)||c.observed_at!=w.tick{return None;}
        let sig=signals(w,c,s,attack_members)?;
        let balance=*s.native_power_balance.known()?;let blackout=*s.blackout.known()?;
        let old_core=self.director.core_at_risk();
        let old_emergency=self.report.as_ref().is_some_and(|r|r.emergency);
        let change=self.director.observe(w.tick,sig);
        let objective=self.director.objective();
        let emergency=self.director.emergency_spending(balance,blackout);
        let interrupt_savings=(!old_core&&sig.core_at_risk)||(!old_emergency&&emergency)
            ||change.is_some_and(|c|matches!(c.after,Objective::RecoverYard|Objective::RecoverIncome|Objective::HoldBase));
        self.report=Some(Report{observed_at:w.tick,session:c.session,epoch:w.authority.epoch,objective,change,
            emergency,core_at_risk:sig.core_at_risk,may_expand:self.director.may_expand()&&!emergency,
            fighting_points:sig.fighting_points,attack_members:sig.attack_members,interrupt_savings});
        self.review_tick=Some(w.tick);
        self.report.as_ref()
    }
}
fn signals(w:&World,c:&Census,s:&StrategicFacts,attack_members:usize)->Option<Signals>{
    if s.complete_threats.known()!=Some(&true)||s.complete_ore.known()!=Some(&true)
        ||s.known_ore.len()>MAX_ORE||s.core_threats.len()>MAX_THREATS||s.raiders.len()>MAX_THREATS{return None;}
    let core=*s.core_at_risk.known()?;
    if core!=!s.core_threats.is_empty(){return None;}
    for a in s.raiders.iter().chain(s.core_threats.iter()){
        if a.session!=c.session||!matches!(CombatFrame::current(w)?.targets.get(a),
            Some(TargetPresence::Hostile{health,..}) if health.known().is_some_and(|&h|h>0)){return None;}
    }
    let e=EconomicFrame::current(w)?;
    let finance=w.production.finance.as_ref().filter(|f|f.observed_at==w.tick)?;
    let credits=*finance.wallet.known()?;
    if credits<0{return None;}
    let physical_points=c.units.values().filter(|u|u.combat&&matches!(u.presence,Presence::Field(_)))
        .map(|u|u.points).fold(0u64,|a,b|a.saturating_add(u64::from(b))).min(i32::MAX as u64) as i32;
    let yards:Vec<_>=c.yards.values().copied().collect();let refineries:Vec<_>=c.refinery_cells.values().copied().collect();
    let stock=strategy_policy::distant_ore_stock(&s.known_ore,&yards,&refineries);
    Some(Signals{campaign:*s.campaign.known()?,field_without_builder:*s.field_without_builder.known()?,
        yards:c.yards.len(),yard_makers:c.yard_makers,
        refineries:c.live.get(&Role::Refinery).copied().unwrap_or(0),
        harvesters:c.live.get(&Role::Miner).copied().unwrap_or(0),
        alternate_income:*s.alternate_income.known()?,raiders_visible:s.raiders.len(),core_at_risk:core,
        attack_members,fighters:c.fighters,fighting_points:physical_points,credits,
        income_per_minute:e.income_per_minute.known().copied(),far_ore_stock:stock})
}
