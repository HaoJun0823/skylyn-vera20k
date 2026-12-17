//! L1 economic strategy. Roles describe interpreted rule effects, not
//! hardcoded type names. The strategy picks a concrete product and delegates
//! factory choice only among explicitly eligible identities.
use crate::core::{ActorId,Domain,Fact,Tick};
use super::{l0::{economy::{EconomyFacts,ore_demand},finance::{Budget,cash_reserve,projected_power_shortfall}},
    production::{DecisionId,FactoryChoice,ProductionDecision,ProductType},world::World};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Role {
    Generator, Refinery, Miner, InfantryFactory, VehicleFactory, InfantryCombat, GroundCombat,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DeliveryKind {
    Unit,
    /// The host's production implementation also supports completing and
    /// verifying placement of this type. A sidebar-ready item alone is NOT
    /// delivery. The current native guest does not support either variant.
    PlacedStructure,
}
#[derive(Clone,Debug)]
pub struct ProductOffer {
    pub roles:BTreeSet<Role>,
    pub kind:DeliveryKind,
    /// Effective signed power contribution; derived from rules.
    pub power:Fact<i32>,
    /// Rule-grounded comparison estimate for this role; not a native fact.
    pub quality:Fact<u64>,
    /// Positive proof that the host supports the complete delivery mechanism.
    pub delivery_supported:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct EconomicFrame {
    pub observed_at:Tick,
    /// Known actual counts, and native planned additions kept separate.
    /// Missing entries mean unknown, not zero.
    pub live:BTreeMap<Role,usize>,
    pub planned:BTreeMap<Role,usize>,
    pub ore:EconomyFacts,
    /// Native power meter plus verified committed future contributions.
    pub planned_power:Fact<(i32,i32)>,
    pub income_per_minute:Fact<i32>,
    pub products:BTreeMap<ProductType,ProductOffer>,
}
impl EconomicFrame {
    pub fn current(world:&World)->Option<&Self> {
        world.economic.as_ref().filter(|e|e.observed_at==world.tick)
    }
    fn count(&self,role:Role)->Option<usize> {
        Some(self.live.get(&role)?.saturating_add(*self.planned.get(&role)?))
    }
}
/// L1 policy supplied by the caller. No hidden strategic goal appears in L2.
#[derive(Clone,Debug)]
pub struct EconomicPolicy {
    pub infantry_target:usize,
    pub ground_combat_target:usize,
    pub permit_ore_expansion:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum EconomicReason {
    RestorePower, RestoreRefining, RestoreMining, OpenInfantry, OpenVehicles,
    ExpandRefining, ExpandMining, ReinforceGround, ReinforceInfantry,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum EconomicReview {
    /// Unmodified L1 concrete decision. L2 may wait, not substitute its goal.
    Proposed{reason:EconomicReason,decision:ProductionDecision},
    NoDemand,
    UnknownEvidence,
    Unavailable(EconomicReason),
    ExistingCommitment,
    AlreadyReviewed,
}
#[derive(Clone,Copy)]
struct Demand { role:Role, reason:EconomicReason, priority:i32, urgent:bool }

impl EconomicPolicy {
    pub fn review(&self,world:&World,budget:Budget,id:DecisionId,deadline:Tick,
        no_progress_limit:Tick)->EconomicReview
    {
        let Some(frame)=EconomicFrame::current(world) else {return EconomicReview::UnknownEvidence;};
        self.review_frame(world,frame,budget,id,deadline,no_progress_limit,0)
    }
    /// Census-driven live counts may replace the legacy pre-aggregated stock.
    /// Planned orders and native finance remain independent observations.
    pub(crate) fn review_frame(&self,world:&World,frame:&EconomicFrame,budget:Budget,
        id:DecisionId,deadline:Tick,no_progress_limit:Tick,expansion_hold:i32)->EconomicReview
    {
        if frame.observed_at!=world.tick{return EconomicReview::UnknownEvidence;}
        let Some(finance)=world.production.finance.as_ref().filter(|f|f.observed_at==world.tick) else {
            return EconomicReview::UnknownEvidence;
        };
        let (Some(refineries),Some(miners),Some(infantry_factories),Some(vehicle_factories),
            Some(ground),Some(infantry),Some(&(output,drain))) =
            (frame.count(Role::Refinery),frame.count(Role::Miner),frame.count(Role::InfantryFactory),
            frame.count(Role::VehicleFactory),frame.count(Role::GroundCombat),
            frame.count(Role::InfantryCombat),frame.planned_power.known())
        else {return EconomicReview::UnknownEvidence;};
        if output<0 || drain<0 || id.0==0 || deadline<=world.tick || no_progress_limit==0 {
            return EconomicReview::UnknownEvidence;
        }
        // Legacy recovery preference: do not bank money for line vehicles
        // while the ore income chain is broken. No hardcoded faction/type IDs.
        let d=if output<drain || (output==0 && frame.count(Role::Generator)==Some(0)) {
            Some(Demand{role:Role::Generator,reason:EconomicReason::RestorePower,priority:100,urgent:true})
        } else if refineries==0 {
            Some(Demand{role:Role::Refinery,reason:EconomicReason::RestoreRefining,priority:95,urgent:true})
        } else if miners==0 && frame.ore.reachable_stock.known().is_some_and(|&s|s>0) {
            Some(Demand{role:Role::Miner,reason:EconomicReason::RestoreMining,priority:90,urgent:true})
        } else if infantry_factories==0 && self.infantry_target>0 {
            Some(Demand{role:Role::InfantryFactory,reason:EconomicReason::OpenInfantry,priority:70,urgent:false})
        } else if vehicle_factories==0 && self.ground_combat_target>0 {
            Some(Demand{role:Role::VehicleFactory,reason:EconomicReason::OpenVehicles,priority:65,urgent:false})
        } else if ground<self.ground_combat_target {
            Some(Demand{role:Role::GroundCombat,reason:EconomicReason::ReinforceGround,priority:60,urgent:false})
        } else if infantry<self.infantry_target {
            Some(Demand{role:Role::InfantryCombat,reason:EconomicReason::ReinforceInfantry,priority:55,urgent:false})
        } else if self.permit_ore_expansion {
            match ore_demand(&frame.ore) {
                Fact::Known(t) if t.refineries>refineries =>Some(Demand{role:Role::Refinery,reason:EconomicReason::ExpandRefining,priority:40,urgent:false}),
                Fact::Known(t) if t.harvesters>miners =>Some(Demand{role:Role::Miner,reason:EconomicReason::ExpandMining,priority:39,urgent:false}),
                Fact::Known(_)=>None,
                _=>return EconomicReview::UnknownEvidence,
            }
        } else {None};
        let Some(d)=d else {return EconomicReview::NoDemand;};
        // Actual legal factory and quote, with rule-derived capability.
        let choices=|role:Role| frame.products.iter().filter_map(|(&ty,offer)| {
            if !offer.roles.contains(&role) || offer.delivery_supported.known()!=Some(&true) {return None;}
            let structure=matches!(role,Role::Generator|Role::Refinery|Role::InfantryFactory|Role::VehicleFactory);
            if structure!=(offer.kind==DeliveryKind::PlacedStructure) {return None;}
            let cost=finance.cost(ty)?;
            let factories:BTreeSet<ActorId>=world.production.factories.iter().filter_map(|(&actor,f)|
                (world.authority.permits(actor,Domain::Production) && f.ready.known()==Some(&true)
                && f.buildable.contains(&ty)).then_some(actor)).collect();
            if factories.is_empty() {return None;}
            Some((ty,offer,cost,factories))
        }).collect::<Vec<_>>();
        let line_floor=choices(Role::GroundCombat).into_iter().map(|(_,_,cost,_)|cost).min().unwrap_or(700);
        let live_chain=frame.live.get(&Role::Refinery).is_some_and(|&v|v>0)
            && frame.live.get(&Role::Miner).is_some_and(|&v|v>0);
        let held=if d.urgent || !live_chain {0} else {cash_reserve(line_floor,frame.income_per_minute.known().copied())};
        // A same-tick explicit expansion saving appointment is advisory
        // and competes only with discretionary new work, never recovery.
        let held=if d.urgent{held}else{held.max(expansion_hold.max(0))};
        let free=budget.reserving(held).free;
        let mut candidates:Vec<_>=choices(d.role).into_iter().filter_map(|(ty,offer,cost,factories)| {
            if free<cost {return None;}
            let power=*offer.power.known()?;
            // Native units may have a power delta in MODs. Evaluate the
            // actual projected meter instead of assuming all units are free.
            if power<0 && projected_power_shortfall(output,drain.saturating_add(power.saturating_neg())) {
                return None;
            }
            if d.role==Role::Generator && power<=0 {return None;}
            let quality=match d.role {
                Role::GroundCombat|Role::InfantryCombat=>offer.quality.known().copied().filter(|&q|q>0)?,
                _=>offer.quality.known().copied().unwrap_or(0),
            };
            Some((ty,cost,quality,factories))
        }).collect();
        // Prefer cost-effective known capabilities; essential recovery favors
        // an affordable first replacement. Stable tie-break by rule identity.
        let combat=matches!(d.role,Role::GroundCombat|Role::InfantryCombat);
        candidates.sort_by_key(|(ty,cost,quality,_)|
            (std::cmp::Reverse(if combat {super::composition::counter_rank(world,*ty).map(|(diverse,score)|(true,diverse,score)).unwrap_or((false,false,0))}else{(false,false,0)}),
             std::cmp::Reverse(if d.urgent {0} else {quality.saturating_mul(1000)/u64::try_from((*cost).max(1)).unwrap_or(1)}),*cost,*ty));
        let Some((product,cost,_,factories))=candidates.into_iter().next() else {
            return EconomicReview::Unavailable(d.reason);
        };
        EconomicReview::Proposed{reason:d.reason,decision:ProductionDecision{
            id,product,quantity:1,priority:d.priority,max_unit_cost:Some(cost),reserve_credits:held,
            factory:FactoryChoice::Delegated(factories),
            allow_resume:true,deadline,no_progress_limit
        }}
    }
}
