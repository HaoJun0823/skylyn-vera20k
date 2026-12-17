//! Optional L1 investment review. Based on legacy assist/investment.rs.
//! The caller explicitly requests capacity investment; L2 only schedules
//! the returned ordinary production decision.
use crate::core::{Fact,Domain,Tick};
use super::{world::World,economy::{EconomicFrame,Role,DeliveryKind},
    production::{ProductionDecision,DecisionId,FactoryChoice,ProductType,LineId},
    l0::{investment::{LineWork,Sample,running_cost,funded_capacity},finance::{Budget,projected_power_shortfall}}};
use std::collections::{BTreeMap,BTreeSet};
#[derive(Clone,Debug)]
pub struct CapacityOffer {
    pub plant:ProductType,
    pub representative:ProductType,
    pub line:LineId,
    pub before:Fact<i32>,
    pub after:Fact<i32>,
}
#[derive(Clone,Debug)]
pub struct CapacityFrame {
    pub observed_at:Tick,
    pub operating:Fact<bool>,
    pub burn_per_minute:Fact<i32>,
    pub lines:BTreeMap<LineId,Sample>,
    pub offers:Vec<CapacityOffer>,
}
#[derive(Default)]
pub struct InvestmentSurvey { lines:BTreeMap<LineId,LineWork> }
impl InvestmentSurvey {
    pub fn observe(&mut self,w:&World,f:&CapacityFrame){
        if f.observed_at!=w.tick{return;}
        self.lines.retain(|id,_|f.lines.contains_key(id));
        for (&id,&sample) in &f.lines{
            if sample.at==w.tick{self.lines.entry(id).or_default().observe(sample);}
        }
    }
    pub fn review(&self,w:&World,f:&CapacityFrame,budget:Budget,reserve:i32,
        id:DecisionId,deadline:Tick)->Option<ProductionDecision>{
        if f.observed_at!=w.tick||f.operating.known()!=Some(&true)||reserve<0
            ||id.0==0||deadline<=w.tick{return None;}
        let burn=*f.burn_per_minute.known()?;
        if burn<0{return None;}
        let e=EconomicFrame::current(w)?;
        let &(output,drain)=e.planned_power.known()?;
        if output<0||drain<0||output<drain{return None;}
        for role in [Role::Refinery,Role::Miner,Role::InfantryFactory,Role::VehicleFactory]{
            if e.live.get(&role).copied().unwrap_or(0)==0{return None;}
        }
        let finance=w.production.finance.as_ref().filter(|f|f.observed_at==w.tick)?;
        let income=e.income_per_minute.known().copied();
        let funds=budget.reserving(reserve);
        let mut candidates=Vec::new();
        for o in &f.offers{
            let Some(work)=self.lines.get(&o.line) else{continue;};
            if !work.saturated_at(w.tick)||work.representative()!=Some(o.representative){continue;}
            let Some(plant)=e.products.get(&o.plant) else{continue;};
            if plant.kind!=DeliveryKind::PlacedStructure||plant.delivery_supported.known()!=Some(&true)
                ||!(plant.roles.contains(&Role::InfantryFactory)||plant.roles.contains(&Role::VehicleFactory)){continue;}
            let Some(&power)=plant.power.known() else{continue;};
            if power<0&&projected_power_shortfall(output,drain.saturating_add(power.saturating_neg())){continue;}
            let (Some(&before),Some(&after),Some(price),Some(unit))=
                (o.before.known(),o.after.known(),finance.cost(o.plant),finance.cost(o.representative)) else{continue;};
            let Some(extra)=running_cost(before,after,unit) else{continue;};
            if !funded_capacity(funds.free,price,unit,extra,burn,income){continue;}
            let factories:BTreeSet<_>=w.production.factories.iter().filter_map(|(&a,p)|
                (w.authority.permits(a,Domain::Production)&&p.ready.known()==Some(&true)
                    &&p.buildable.contains(&o.plant)).then_some(a)).collect();
            if factories.is_empty(){continue;}
            candidates.push((std::cmp::Reverse(i64::from(before-after)*1000/i64::from(before)),
                price,o.plant,o.line,factories));
        }
        candidates.sort_by_key(|c|(c.0,c.1,c.2,c.3));
        let (_,price,product,_,factories)=candidates.into_iter().next()?;
        Some(ProductionDecision{id,product,quantity:1,priority:35,max_unit_cost:Some(price),
            reserve_credits:reserve,factory:FactoryChoice::Delegated(factories),
            allow_resume:true,deadline,no_progress_limit:600})
    }
}


#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Service { Refining, Repair, AirDocks }
#[derive(Clone,Debug)]
pub struct ServiceOffer {
    pub service:Service,
    pub plant:ProductType,
    pub capacity_gain:Fact<u32>,
    pub compatible:Fact<bool>,
    pub representative:Option<ProductType>,
}
#[derive(Clone,Debug)]
pub struct ServiceFrame {
    pub observed_at:Tick,
    pub operating:Fact<bool>,
    pub burn:Fact<i32>,
    pub facilities:BTreeMap<Service,usize>,
    pub pressure:BTreeMap<Service,usize>,
    pub ore_demand:Fact<bool>,
    pub miners:Fact<usize>,
    pub long_haul:Fact<bool>,
    pub air_demand:Fact<bool>,
    pub offers:Vec<ServiceOffer>,
}
#[derive(Default)]
pub struct ServiceSurvey {
    loads:BTreeMap<Service,super::l0::investment::ServiceLoad>,
}
impl ServiceSurvey {
    pub fn observe(&mut self,w:&World,f:&ServiceFrame){
        if f.observed_at!=w.tick{return;}
        self.loads.retain(|s,_|f.pressure.contains_key(s));
        for (&s,&n) in &f.pressure{
            self.loads.entry(s).or_default().observe(w.tick,n);
        }
    }
    pub fn review(&self,w:&World,f:&ServiceFrame,budget:Budget,reserve:i32,
        id:DecisionId,deadline:Tick)->Option<ProductionDecision>{
        if f.observed_at!=w.tick||f.operating.known()!=Some(&true)
            ||reserve<0||id.0==0||deadline<=w.tick{return None;}
        let e=EconomicFrame::current(w)?;
        let &(output,drain)=e.planned_power.known()?;
        if output<0||drain<0||output<drain{return None;}
        let burn=*f.burn.known()?;
        if burn<0{return None;}
        let finance=w.production.finance.as_ref().filter(|v|v.observed_at==w.tick)?;
        let income=e.income_per_minute.known().copied();
        let funds=budget.reserving(reserve);
        let mut choices=Vec::new();
        for o in &f.offers{
            let Some(&count)=f.facilities.get(&o.service) else{continue;};
            if count==0||o.compatible.known()!=Some(&true)
                ||!o.capacity_gain.known().is_some_and(|&n|n>0){continue;}
            let sustained=|n|self.loads.get(&o.service).is_some_and(|l|l.sustained(w.tick,n));
            let needed=match o.service{
                Service::Refining=>f.ore_demand.known()==Some(&true)
                    &&f.miners.known().is_some_and(|&n|n>=count.saturating_mul(2))
                    &&(sustained(1)||f.long_haul.known()==Some(&true)),
                Service::Repair=>sustained(count.saturating_add(1)),
                Service::AirDocks=>f.air_demand.known()==Some(&true)&&sustained(1),
            };
            if !needed{continue;}
            let Some(plant)=e.products.get(&o.plant) else{continue;};
            if plant.kind!=DeliveryKind::PlacedStructure||plant.delivery_supported.known()!=Some(&true){continue;}
            if o.service==Service::Refining&&!plant.roles.contains(&Role::Refinery){continue;}
            let Some(&power)=plant.power.known() else{continue;};
            if power<0&&projected_power_shortfall(output,drain.saturating_add(power.saturating_neg())){continue;}
            let Some(price)=finance.cost(o.plant).filter(|&p|p>0) else{continue;};
            if funds.free<price{continue;}
            let unit=o.representative.and_then(|p|finance.cost(p)).filter(|&p|p>0);
            let funded=match o.service{
                Service::Repair=>true,
                Service::Refining=>income.is_some_and(|n|n>0)
                    ||unit.is_some_and(|p|funds.free>=price.saturating_add(p.saturating_mul(2))),
                Service::AirDocks=>unit.is_some_and(|p|funded_capacity(funds.free,price,p,0,burn,income)),
            };
            if !funded{continue;}
            let factories:BTreeSet<_>=w.production.factories.iter().filter_map(|(&a,p)|
                (w.authority.permits(a,Domain::Production)&&p.ready.known()==Some(&true)
                    &&p.buildable.contains(&o.plant)).then_some(a)).collect();
            if !factories.is_empty(){choices.push((o.service,price,o.plant,factories));}
        }
        choices.sort_by_key(|c|(c.0,c.1,c.2));
        let (_,price,product,factories)=choices.into_iter().next()?;
        Some(ProductionDecision{id,product,quantity:1,priority:34,max_unit_cost:Some(price),
            reserve_credits:reserve,factory:FactoryChoice::Delegated(factories),
            allow_resume:true,deadline,no_progress_limit:600})
    }
}
