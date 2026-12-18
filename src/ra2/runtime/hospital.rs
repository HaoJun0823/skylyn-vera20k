//! M09–M10: one free ordinary infantry hospital transaction. Admission is a
//! current adjacent-cell witness; native Enter remains docking authority.
//! Never infer boarding or discharge from disappearance, a receipt or time.
use super::{HostSnapshot,Order,Report,Runtime,front::rotation::Post,mobility as m,specialist::Identity};
use crate::core::*;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Quote{pub at:Tick,pub patient:Identity,pub from:Post,pub hp:i64,pub strength:i64,
    pub facility:Identity,pub location:Post}
/// A single reversible leg to the positively witnessed hospital apron.
/// Arrival is not medical care; a fresh Enter quote is still mandatory.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Approach{pub q:Quote,pub start:Post}
impl Approach{
    pub fn valid(self,f:&HostSnapshot)->bool{
        let dx=self.start.xy.0.abs_diff(self.q.from.xy.0);
        let dy=self.start.xy.1.abs_diff(self.q.from.xy.1);
        self.q.valid(f)&&(1..=4).contains(&dx.max(dy))&&(dx==0||dy==0||dx==dy)
            &&f.aux_production.theater.as_ref().is_some_and(|t|t.contacts.iter().all(|c|m::distance(c.at,self.start)>18))
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Observation{
    Approached{patient:Identity,at:Post},
    Inside{patient:i64,ty:i64,facility:i64,facility_ty:i64,hp:i64},
    Returned{patient:ActorId,ty:i64,facility:ActorId,facility_ty:i64,at:Post,hp:i64,strength:i64},
}
#[derive(Clone,Debug,Default)]
pub struct Frame{pub at:Tick,pub quote:Option<Quote>,pub approach:Option<Approach>,pub observation:Option<Observation>}
impl Quote{
    pub fn valid(self,f:&HostSnapshot)->bool{
        self.at==f.now&&self.hp>0&&self.strength>0&&self.hp.saturating_mul(5)<=self.strength.saturating_mul(3)
            &&self.patient.id!=self.facility.id&&f.own_types.contains(&(self.patient.id,self.patient.ty))
            &&f.own_types.contains(&(self.facility.id,self.facility.ty))
            &&f.auth.permits(self.patient.id,Domain::Forces)&&f.auth.permits(self.facility.id,Domain::Forces)
            &&((self.from.xy.0.checked_add(1)==Some(self.location.xy.0)&&self.from.xy.1==self.location.xy.1)
                ||(self.from.xy.1.checked_add(1)==Some(self.location.xy.1)&&self.from.xy.0==self.location.xy.0))
            &&f.aux_production.theater.as_ref().is_some_and(|t|t.at==f.now&&t.contacts_complete
                &&t.contacts.iter().all(|c|m::distance(c.at,self.location)>18&&m::distance(c.at,self.from)>18))
    }
}
#[derive(Clone,Copy)]
struct Pending{q:Quote,task:TaskId,sent:Tick,inside:bool,restored:bool}
#[derive(Clone,Copy)]
struct Leg{q:Approach,task:TaskId,sent:Tick}
#[derive(Default)]
pub(super) struct State{pending:Option<Pending>,leg:Option<Leg>,retry:Tick}
#[derive(Default)]
pub(super) struct Recovery{pending:Option<Pending>,retry:Tick}
impl State{
    pub(super) fn suspend(&mut self)->Recovery{self.leg=None;Recovery{pending:self.pending.take().map(|mut p|{p.restored=true;p}),retry:self.retry}}
    pub(super) fn restore(&mut self,r:Recovery){self.pending=r.pending;self.retry=r.retry;}
}
impl Runtime{
    pub fn hospital_interest(&self)->Option<Quote>{self.hospital.pending.map(|p|p.q)}
    pub fn hospital_approach_interest(&self)->Option<Approach>{self.hospital.leg.map(|l|l.q)}
    pub(super) fn hospital_step(&mut self,f:&HostSnapshot,frame:&Frame,allow:bool,sink:&mut impl CommandSink<Order>)->(Report,bool){
        if !f.autonomous||frame.at!=f.now||f.stamp.tick!=f.now{return(Report::Waiting,false);}
        let now=f.now;let scope=CommandScope::HospitalService;
        if let Some(mut p)=self.hospital.pending{
            let q=p.q;
            if now>p.sent{
                match frame.observation{
                    Some(Observation::Inside{patient,ty,facility,facility_ty,hp}) if patient==q.patient.id.native&&ty==q.patient.ty
                        &&facility==q.facility.id.native&&facility_ty==q.facility.ty&&hp>0&&hp<=q.strength
                        &&!f.own_handles.contains(&patient)&&f.own_types.iter().any(|(id,ty)|id.native==facility&&*ty==facility_ty)=>{
                        p.inside=true;self.hospital.pending=Some(p);
                    }
                    Some(Observation::Returned{patient,ty,facility,facility_ty,at,hp,strength})
                        if p.inside&&patient.native==q.patient.id.native&&ty==q.patient.ty
                            &&facility.native==q.facility.id.native&&facility_ty==q.facility.ty
                            &&hp==strength&&strength==q.strength&&m::distance(at,q.location)<=6
                            &&f.own_types.contains(&(patient,ty))&&f.own_types.contains(&(facility,facility_ty))
                            &&self.gateway.effect(scope,p.task,&Order::Hospital{q},now)=>{
                        if !p.restored{self.l2.observe(p.task,Evidence::Satisfied,now);}
                        self.hospital.pending=None;self.hospital.retry=now.saturating_add(120);
                        return(Report::Observed,false);
                    }
                    _=>{}
                }
            }
            if now>=p.sent.saturating_add(900){self.gateway.time_out(scope);if !p.restored{self.l2.cancel(p.task);}}
            return(Report::Waiting,false);
        }
        if let Some(l)=self.hospital.leg{
            let q=l.q.q;let order=Order::HospitalApproach{a:l.q};
            let arrived=now>l.sent&&f.own_types.contains(&(q.patient.id,q.patient.ty))
                &&frame.observation==Some(Observation::Approached{patient:q.patient,at:q.from});
            if arrived{
                self.gateway.observe_reversible(q.patient.id,l.task,1,&order,now);
                self.l2.observe(l.task,Evidence::Satisfied,now);
                self.hospital.leg=None;
                self.hospital.retry=now.saturating_add(15);
                return(Report::Observed,false);
            }
            if now>=l.sent.saturating_add(240)||!f.own_types.contains(&(q.patient.id,q.patient.ty))
                ||!f.own_types.contains(&(q.facility.id,q.facility.ty)){
                self.l2.cancel(l.task);self.hospital.leg=None;self.hospital.retry=now.saturating_add(180);
            }
            return(Report::Waiting,false);
        }
        if !allow||now<self.hospital.retry||self.gateway.pending(scope){return(Report::Waiting,false);}
        let direct=frame.quote.filter(|q|q.valid(f));
        if direct.is_none()&&let Some(a)=frame.approach.filter(|a|a.valid(f)){
            let q=a.q;let id=q.patient.id;let order=Order::HospitalApproach{a};
            if self.specialist_blocked().contains(&id.native)||self.specialist_blocked().contains(&q.facility.id.native)
                ||self.l2.holder(&Resource::Actor(q.facility.id)).is_some(){return(Report::Waiting,false);}
            let Ok(task)=self.l2.assign(TaskSpec{actor:id,domain:Domain::Forces,goal:order,
                claims:vec![Resource::Shared("house.hospital".into()),Resource::Shared(format!("combat.post:{}",q.from.cell.0))],
                deadline:now.saturating_add(240),no_progress_limit:240},&f.auth,now)else{return(Report::Waiting,false);};
            let proposal=Proposal{task,revision:1,actor:id,domain:Domain::Forces,action:order};
            if self.gateway.submit(&self.l2,&f.auth,now,proposal,sink)==Submit::Submitted{
                self.hospital.leg=Some(Leg{q:a,task,sent:now});return(Report::Submitted,true);
            }
            self.l2.cancel(task);self.hospital.retry=now.saturating_add(180);return(Report::Waiting,true);
        }
        let Some(q)=direct else{return(Report::Waiting,false);};
        let id=q.patient.id;let order=Order::Hospital{q};
        if self.specialist_blocked().contains(&id.native)||self.specialist_blocked().contains(&q.facility.id.native)
            ||self.l2.holder(&Resource::Actor(q.facility.id)).is_some(){return(Report::Waiting,false);}
        let Ok(task)=self.l2.assign(TaskSpec{actor:id,domain:Domain::Forces,goal:order,
            claims:vec![Resource::Shared("house.hospital".into()),Resource::Shared(format!("hospital.facility:{}",q.facility.id.native))],
            deadline:now.saturating_add(900),no_progress_limit:900},&f.auth,now)else{return(Report::Waiting,false);};
        let proposal=Proposal{task,revision:1,actor:id,domain:Domain::Forces,action:order};
        if self.gateway.submit_guarded(scope,&self.l2,&f.auth,now,proposal,sink)==Submit::Submitted{
            self.hospital.pending=Some(Pending{q,task,sent:now,inside:false,restored:false});
            return(Report::Submitted,true);
        }
        self.l2.cancel(task);self.hospital.retry=now.saturating_add(180);(Report::Waiting,true)
    }
}
