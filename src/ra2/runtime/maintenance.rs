//! Bounded, paid vehicle depot visit. Contact and departure are observed
//! separately from order submission. No hidden dock slot or repair switch.
use super::{HostSnapshot,Order,Report,Role,Runtime,front::rotation::Post,
    specialist::Identity,mobility::distance};
use crate::{core::*,ra2::l0::plan_policy::BuildPlanItem as Item};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Quote{
    pub tick:Tick,pub patient:Identity,pub from:Post,pub hp:i64,pub strength:i64,
    pub depot:Identity,pub location:Post,pub reserve:i64,pub backup:Option<Identity>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Observation{
    pub tick:Tick,pub patient:Identity,pub depot:Identity,pub at:Post,
    pub hp:i64,pub strength:i64,pub entering:bool,pub directed:bool,
}
#[derive(Clone,Copy,Debug,Default)]
pub struct Frame{pub at:Tick,pub quote:Option<Quote>,pub observation:Option<Observation>}
/// Upper estimate for a full-health-length visit. Native stock uses integer
/// Strength/RepairStep and charges at least 1; Phobos may use fractional
/// steps. Round up with a 1-credit margin for native float truncation.
/// Ongoing new damage can exceed this bound; new orders avoid observed threats.
pub fn repair_reserve(strength:i64,price:i64,step:i64,percent_bp:i64)->Option<i64>{
    if strength<=0||price<=0||step<=0||step>strength||!(1..=10000).contains(&percent_bp){return None;}
    let denominator=(strength/step).checked_mul(10000)?;
    let charge=price.checked_mul(percent_bp)?.checked_add(denominator-1)?.checked_div(denominator)?.checked_add(1)?;
    let visits=strength.checked_add(step-1)?.checked_div(step)?;
    charge.checked_mul(visits)
}
impl Quote{
    pub fn valid(self,f:&HostSnapshot)->bool{
        self.tick==f.now&&f.stamp.tick==f.now&&f.own_pages>0
            &&self.hp>0&&self.strength>0&&self.hp.saturating_mul(5)<=self.strength.saturating_mul(3)
            &&self.reserve>0&&self.from.cell.0!=0&&self.location.cell.0!=0
            &&self.patient.id!=self.depot.id&&(1..=6).contains(&distance(self.from,self.location))
            &&f.own_types.contains(&(self.patient.id,self.patient.ty))&&f.own_handles.contains(&self.patient.id.native)
            &&f.own_types.contains(&(self.depot.id,self.depot.ty))&&f.own_handles.contains(&self.depot.id.native)
            &&f.auth.permits(self.patient.id,Domain::Forces)&&f.auth.permits(self.depot.id,Domain::Production)
            &&(!f.assets.iter().any(|a|a.id==self.patient.id&&a.role==Role::Truck)
                ||self.backup.is_some_and(|b|b.id!=self.patient.id&&f.assets.iter().any(|a|a.id==b.id&&a.ty==b.ty&&a.role==Role::Truck)))
            &&f.assets.iter().any(|a|a.id==self.depot.id&&a.ty==self.depot.ty&&a.role==Role::Building(Item::Repair)
                &&a.cell==self.location.cell&&a.ready)
            &&f.aux_production.theater.as_ref().is_some_and(|t|t.at==f.now&&t.contacts_complete&&t.contacts.iter()
                .all(|c|distance(c.at,self.location)>18&&distance(c.at,self.from)>18))
    }
}
#[derive(Clone,Copy)]
pub(super) struct Pending{
    pub q:Quote,task:TaskId,sent:Tick,contact:bool,healed_near:Option<Post>,pub detached:bool,
}
impl Runtime{
    pub fn repair_interest(&self)->Option<Quote>{self.recovered.repair.map(|p|p.q)}
    /// After suspension the old task token is evidence only. A later matching
    /// raw/type scene may settle a previously witnessed service, not regrant.
    pub(super) fn observe_repair(&mut self,f:&HostSnapshot)->bool{
        let Some(mut p)=self.recovered.repair else{return false;};
        let Some(o)=f.aux_production.maintenance.as_ref().filter(|m|m.at==f.now).and_then(|m|m.observation)else{return false;};
        let q=p.q;let order=Order::RepairVehicle{q};let scope=CommandScope::VehicleRepair;
        if !f.complete_after(p.sent)||o.tick!=f.now||o.patient.id.native!=q.patient.id.native||o.patient.ty!=q.patient.ty
            ||o.depot.id.native!=q.depot.id.native||o.depot.ty!=q.depot.ty||o.strength!=q.strength
            ||!f.own_types.contains(&(o.patient.id,o.patient.ty))||!f.own_types.contains(&(o.depot.id,o.depot.ty))
            ||!f.own_handles.contains(&o.patient.id.native)||!f.own_handles.contains(&o.depot.id.native)
            ||(!p.detached&&(o.patient!=q.patient||o.depot!=q.depot))
            ||o.hp<=0||o.hp>o.strength||!self.gateway.pending_attempt(scope).is_some_and(|a|a.task==p.task&&a.action==order&&a.tick==p.sent){return false;}
        let near=distance(o.at,q.location)<=3;
        // New contact can only be learned on the original continuous
        // identity. A retired obligation can use positive pre-rearm witness.
        if !p.detached&&o.patient==q.patient&&o.depot==q.depot&&near&&(o.entering||o.directed){p.contact=true;}
        if p.contact&&near&&o.hp>q.hp&&(o.entering||o.directed||p.healed_near.is_none()){p.healed_near=Some(o.at);}
        self.recovered.repair=Some(p);
        if !p.contact||p.healed_near.is_none_or(|at|at.cell==o.at.cell)||o.hp!=o.strength||o.entering||o.directed{return false;}
        if !self.gateway.effect(scope,p.task,&order,f.now){return false;}
        self.recovered.repair=None;
        if !p.detached&&q.patient.id.session==self.session{
            self.l2.observe(p.task,Evidence::Satisfied,f.now);
            self.l2.cancel(p.task);
        }
        true
    }
    pub(super) fn start_repair(&mut self,f:&HostSnapshot,sink:&mut impl CommandSink<Order>)->Report{
        if !f.autonomous||self.recovered.repair.is_some()||self.gateway.pending(CommandScope::VehicleRepair)
            ||self.spending_quarantined(f)||self.strategy.recovery_spending(){return Report::Waiting;}
        let Some(q)=f.aux_production.maintenance.as_ref().filter(|m|m.at==f.now).and_then(|m|m.quote)else{return Report::Waiting;};
        let Some(floor)=f.district.as_ref().and_then(|d|d.roster.as_ref()).and_then(|r|r.reserve)else{return Report::Waiting;};
        let free=f.cash.saturating_sub(self.committed()).saturating_sub(self.yard_hold).saturating_sub(floor).saturating_sub(self.cash_cushion(f));
        if !q.valid(f)||free<q.reserve.saturating_add(1000)||self.specialist_blocked().contains(&q.patient.id.native){return Report::Waiting;}
        let order=Order::RepairVehicle{q};
        let Ok(task)=self.l2.assign(TaskSpec{actor:q.patient.id,domain:Domain::Forces,goal:order,
            claims:vec![Resource::Shared("house.repair_depot".into())],deadline:f.now.saturating_add(3600),
            no_progress_limit:3600},&f.auth,f.now)else{return Report::Waiting;};
        let revision=self.l2.task(task).map_or(0,|t|t.revision);
        if self.submit_order(Proposal{actor:q.patient.id,task,domain:Domain::Forces,revision,action:order},f,sink)==Submit::Submitted{
            self.recovered.repair=Some(Pending{q,task,sent:f.now,contact:false,healed_near:None,detached:false});
            return Report::Submitted;
        }
        self.l2.cancel(task);
        Report::Waiting
    }
}
