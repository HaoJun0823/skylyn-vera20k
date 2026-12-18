//! M08–M18: native charge/event reconciliation, conservative area decisions,
//! paid obligations, and separately labelled post-launch witnesses.
use super::{HostSnapshot,Order,Report,Runtime,theater::{Core,Frame as Theater,Focus},mobility::{self as m,Contact},front::rotation::Post};
use crate::core::*;
use std::collections::{BTreeMap,BTreeSet};
pub mod area;
use area::*;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind{Paradrop,Recon,Missile,Storm,Mutator,Dominator,Curtain,Shield,Reveal,Delivery}
impl Kind{
    pub fn destructive(self)->bool{matches!(self,Self::Missile|Self::Storm|Self::Mutator|Self::Dominator)}
    pub fn area(self)->bool{!matches!(self,Self::Paradrop|Self::Recon)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Quote{pub kind:Kind,pub at:Tick,pub provider:ActorId,pub provider_ty:i64,pub raw:i64,pub ty:i64,pub type_id:i32,
    pub core:Core,pub threat:Contact,pub target:Post}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Charge{pub raw:i64,pub ty:i64,pub ready:bool,pub percent:i64}
#[derive(Clone,Debug,Default)]
pub struct Frame{pub at:Tick,pub quote:Option<Quote>,pub charge:Vec<Charge>,pub proof:Option<Proof>,
    pub core_health:Vec<CoreHealth>,pub samples:Vec<Sample>,pub reveal_probe:Vec<Post>,pub arrival_baseline:Option<Vec<i64>>}
impl Quote{
    pub fn valid(self,f:&HostSnapshot,theater:&Theater,frame:&Frame)->bool{
        self.at==f.now&&theater.at==f.now&&frame.at==f.now&&theater.contacts_complete
            &&self.core.live(f)&&self.raw!=0&&self.ty!=0&&!f.own_handles.contains(&self.threat.id)
            &&theater.contacts.contains(&self.threat)
            &&f.own_types.contains(&(self.provider,self.provider_ty))
            &&f.assets.iter().any(|a|a.id==self.provider&&a.ty==self.provider_ty&&a.ready)
            &&f.auth.permits(self.provider,Domain::Abilities)
            &&frame.charge.contains(&Charge{raw:self.raw,ty:self.ty,ready:true,percent:100})
            &&if self.kind.area(){
                f.power.is_some_and(|p|p>=0)&&frame.proof.as_ref().is_some_and(|p|p.valid(self,f,theater,&BTreeSet::new()))
            }else{
                theater.defense()==Some(Focus{target:self.threat,threatened:Some(self.core)})
                    &&match self.kind{
                        Kind::Paradrop=>(4..=12).contains(&m::distance(self.core.at,self.target))
                            &&theater.contacts.iter().all(|c|m::distance(c.at,self.target)>8),
                        Kind::Recon=>self.target==self.threat.at&&m::distance(self.core.at,self.target)<=18,
                        _=>false,
                    }
            }
    }
}
#[derive(Clone,Debug)]
struct Pending{q:Quote,task:TaskId,sent:Tick,event:Option<Tick>,restored:bool,debit:i64,watch:Watch}
#[derive(Default)]
pub(super) struct State{enabled:bool,pending:Option<Pending>,retry:Tick,watches:Vec<Watch>,outcomes:Vec<Outcome>,
    hazards:Vec<Hazard>,core_previous:BTreeMap<ActorId,(CoreHealth,Tick)>}
#[derive(Default)]
pub(super) struct Recovery{pending:Option<Pending>,retry:Tick,watches:Vec<Watch>,outcomes:Vec<Outcome>,hazards:Vec<Hazard>}
impl Pending{
    fn event(&mut self,at:Tick,type_id:i32,cell:i64)->bool{
        if at<self.sent||at>self.sent.saturating_add(300)||type_id!=self.q.type_id||cell!=self.q.target.cell.0{return false;}
        self.event=Some(self.event.map_or(at,|old|old.min(at)));true
    }
}
impl Recovery{
    pub(super) fn event(&mut self,at:Tick,type_id:i32,cell:i64)->bool{
        self.pending.as_mut().is_some_and(|p|p.event(at,type_id,cell))
    }
}
impl State{
    pub(super) fn reserved(&self)->i64{self.pending.as_ref().map_or(0,|p|p.debit)}
    pub(super) fn suspend(&mut self)->Recovery{Recovery{pending:self.pending.take().map(|mut p|{p.restored=true;p}),retry:self.retry,
        watches:std::mem::take(&mut self.watches),outcomes:std::mem::take(&mut self.outcomes),hazards:std::mem::take(&mut self.hazards)}}
    pub(super) fn restore(&mut self,r:Recovery){self.pending=r.pending;self.retry=r.retry;self.watches=r.watches;
        self.outcomes=r.outcomes;self.hazards=r.hazards;self.core_previous.clear();}
    fn finish(&mut self,w:&Watch,now:Tick,effect:Effect){
        self.outcomes.push(Outcome{sent:w.request.sent,launched:w.launched,at:now,kind:w.request.kind,center:w.request.center,effect});
        if self.outcomes.len()>16{self.outcomes.remove(0);}
    }
    fn observe(&mut self,frame:&Frame,now:Tick){
        for w in std::mem::take(&mut self.watches){
            if let Some(e)=frame.samples.iter().find_map(|s|w.observe(s,now)){self.finish(&w,now,e);}
            else if now>=w.until{self.finish(&w,now,Effect::Unverified);}
            else{self.watches.push(w);}
        }
        self.hazards.retain(|h|now<h.until);
    }
}
impl Runtime{
    pub fn set_ability_events(&mut self,enabled:bool){self.ability.enabled=enabled;}
    pub fn ability_events_enabled(&self)->bool{self.ability.enabled}
    pub fn ability_interest(&self)->Option<(i64,i64)>{self.ability.pending.as_ref().map(|p|(p.q.raw,p.q.ty))}
    pub fn ability_watches(&self)->Vec<WatchRequest>{
        self.ability.watches.iter().map(|w|w.request.clone()).chain(self.ability.pending.iter().map(|p|p.watch.request.clone())).collect()
    }
    pub fn ability_outcomes(&self)->&[Outcome]{&self.ability.outcomes}
    pub fn ability_hazards(&self,now:Tick)->Vec<Hazard>{self.ability.hazards.iter().copied().filter(|h|now<h.until).collect()}
    pub fn ability_protected(&self)->BTreeSet<i64>{
        let mut set:BTreeSet<_>=self.specialist_targets().iter().map(|t|t.raw).collect();
        set.extend(self.group_sites().iter().map(|s|s.raw));set.extend(self.specialist_blocked());set
    }
    pub fn ability_event(&mut self,at:Tick,type_id:i32,cell:i64)->bool{
        self.ability.pending.as_mut().is_some_and(|p|p.event(at,type_id,cell))
    }
    pub(super) fn ability_step(&mut self,f:&HostSnapshot,frame:&Frame,sink:&mut impl CommandSink<Order>)->(Report,bool){
        if !f.autonomous||frame.at!=f.now||f.stamp.tick!=f.now||f.own_pages==0{return(Report::Waiting,false);}
        let now=f.now;let scope=CommandScope::StrategicAbility;
        self.ability.observe(frame,now);
        let mut declining=BTreeSet::new();
        self.ability.core_previous.retain(|id,(_,at)|now.saturating_sub(*at)<=180&&f.own_types.iter().any(|(i,_)|i==id));
        if let Some(t)=f.aux_production.theater.as_ref().filter(|t|t.at==now&&t.contacts_complete){
            for h in &frame.core_health{
                let Some(c)=t.cores.iter().find(|c|c.id.native==h.raw&&c.ty==h.ty&&c.at==h.at&&c.live(f))else{continue;};
                if h.hp<=0||h.strength<=0||h.hp>h.strength{continue;}
                if self.ability.core_previous.get(&c.id).is_some_and(|(old,at)|
                    *at<now&&now-*at<=180&&old.ty==h.ty&&old.at==h.at&&old.strength==h.strength&&old.hp>h.hp){
                    declining.insert(c.id);
                }
                self.ability.core_previous.insert(c.id,(*h,now));
            }
        }
        if let Some(p)=self.ability.pending.clone(){
            let effect=p.event.is_some_and(|t|now>t)&&frame.charge.iter().any(|c|c.raw==p.q.raw&&c.ty==p.q.ty&&!c.ready&&(0..100).contains(&c.percent));
            let order=Order::Ability{q:p.q};
            if effect&&self.gateway.effect(scope,p.task,&order,now){
                if !p.restored{self.l2.observe(p.task,Evidence::Satisfied,now);}
                let mut w=p.watch;w.launched=p.event.unwrap_or(now);
                w.until=w.launched.saturating_add(w.until);
                if matches!(p.q.kind,Kind::Curtain|Kind::Shield)
                    ||matches!(p.q.kind,Kind::Recon|Kind::Reveal)&&w.request.cells.is_empty()
                    ||matches!(p.q.kind,Kind::Paradrop|Kind::Delivery)&&!w.arrivals_tracked{
                    self.ability.finish(&w,now,Effect::ActivationOnly);
                }else{
                    self.ability.watches.push(w);self.ability.observe(frame,now);
                }
                self.ability.pending=None;self.ability.retry=now.saturating_add(300);
                return(Report::Observed,false);
            }
            if now>=p.sent.saturating_add(450){self.gateway.time_out(scope);if !p.restored{self.l2.cancel(p.task);}}
            // Keep unknown obligation, including after timeout. No repeat fire.
            return(Report::Waiting,false);
        }
        if !self.ability.enabled||self.gateway.pending(scope)||now<self.ability.retry||self.ability.watches.len()>=4{return(Report::Waiting,false);}
        let Some(theater)=&f.aux_production.theater else{return(Report::Waiting,false);};
        let Some(q)=frame.quote.filter(|q|q.valid(f,theater,frame))else{return(Report::Waiting,false);};
        let baseline=frame.arrival_baseline.as_ref().filter(|rows|rows.len()<=512&&rows.iter().all(|r|*r!=0)
            &&rows.iter().copied().collect::<BTreeSet<_>>().len()==rows.len()&&f.own_handles.iter().all(|r|rows.contains(r)));
        let mut debit=0;let mut cells=frame.reveal_probe.clone();let mut payload=Vec::new();let mut targets=Vec::new();let mut reach=8;let mut duration=900;
        if q.kind.area(){
            let Some(p)=frame.proof.as_ref()else{return(Report::Waiting,false);};
            let mut protected=self.ability_protected();
            protected.extend(p.rows.iter().filter(|r|self.l2.holder(&Resource::Shared(format!("specialist.target:{}",r.raw))).is_some()).map(|r|r.raw));
            if !p.valid(q,f,theater,&protected){return(Report::Waiting,false);}
            if q.kind==Kind::Shield&&(!declining.contains(&q.core.id)
                ||theater.defense().is_none_or(|focus|focus.threatened!=Some(q.core))
                ||!frame.core_health.iter().any(|h|h.raw==q.core.id.native&&h.ty==q.core.ty&&h.at==q.core.at
                    &&p.rows.iter().any(|r|r.own==Some(q.core.id)&&r.hp==h.hp&&r.strength==h.strength))){return(Report::Waiting,false);}
            if q.kind==Kind::Delivery&&baseline.is_none(){return(Report::Waiting,false);}
            debit=p.profile.debit;cells=p.unseen.clone();payload=p.profile.payload.clone();reach=p.profile.reach;
            duration=if q.kind.destructive(){p.profile.hold}else{900};
            if debit>0{
                let Some(reserve)=f.district.as_ref().and_then(|d|d.roster.as_ref()).and_then(|r|r.reserve)else{return(Report::Waiting,false);};
                if self.spending_quarantined(f)||self.strategy.recovery_spending()
                    ||f.cash.saturating_sub(self.committed_for(f)).saturating_sub(self.yard_hold)
                        .saturating_sub(reserve.max(self.last_miner_reserve(f))).saturating_sub(self.cash_cushion(f))
                        <debit.saturating_add(3000){return(Report::Waiting,false);}
            }
            targets=p.rows.iter().copied().filter(|r|r.side==Side::Enemy&&m::distance(r.at,q.target)<=reach).collect();
            if q.kind.destructive()&&(self.ability.hazards.len()>=4||self.ability.hazards.iter().any(|h|
                m::distance(h.center,q.target)<=h.radius.saturating_add(p.profile.guard))){return(Report::Waiting,false);}
        }
        if self.ability.hazards.iter().any(|h|m::distance(h.center,q.target)<=h.radius){return(Report::Waiting,false);}
        let id=q.provider;let order=Order::Ability{q};
        let Ok(task)=self.l2.assign(TaskSpec{actor:id,domain:Domain::Abilities,goal:order,claims:vec![Resource::Shared("house.strategic-ability".into())],
            deadline:now.saturating_add(450),no_progress_limit:450},&f.auth,now)else{return(Report::Waiting,false);};
        let proposal=Proposal{task,revision:1,actor:id,domain:Domain::Abilities,action:order};
        if self.gateway.submit_guarded(scope,&self.l2,&f.auth,now,proposal,sink)==Submit::Submitted{
            if q.kind.destructive(){if let Some(p)=&frame.proof{self.ability.hazards.push(Hazard{center:q.target,radius:p.profile.guard,until:now.saturating_add(p.profile.hold).saturating_add(300)});}}
            let watch=Watch{request:WatchRequest{sent:now,kind:q.kind,center:q.target,cells,payload,reach},
                launched:0,until:duration,before:baseline.map_or_else(||f.own_handles.iter().copied().collect(),|rows|rows.iter().copied().collect()),
                arrivals_tracked:baseline.is_some(),targets};
            self.ability.pending=Some(Pending{q,task,sent:now,event:None,restored:false,debit,watch});return(Report::Submitted,true);
        }
        self.l2.cancel(task);self.ability.retry=now.saturating_add(180);(Report::Waiting,true)
    }
}
