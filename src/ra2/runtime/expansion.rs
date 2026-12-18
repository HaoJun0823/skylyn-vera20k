//! M09: objective-bound MCV purchase and local expansion. No speculative
//! deployment/hidden route. A paid product is not a deployed yard.
use super::{HostSnapshot,Order,Report,Role,Runtime,front::rotation::Post,mobility as m};
use crate::{core::*,ra2::l0::plan_policy::BuildPlanItem as Item};
use super::{Line,reinforce::Product,service::District};
use std::collections::BTreeSet;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Plot{pub actor:ActorId,pub ty:i64,pub into:i64,pub goal:Post,pub origin:Post,pub size:(u16,u16)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Action{pub plot:Plot,pub from:Post,pub post:Option<Post>}
#[derive(Clone,Debug)]
pub struct Quote{pub at:Tick,pub action:Action,pub ore:Vec<Post>}
impl Quote{
    pub fn stock(&self)->u32{self.ore.iter().map(|p|p.cell).collect::<BTreeSet<_>>().len().try_into().unwrap_or(u32::MAX)}
    pub fn valid(&self,f:&HostSnapshot)->bool{
        let a=self.action;let p=a.plot;
        self.at==f.now&&f.stamp.tick==f.now&&self.stock()>=16&&(3..=4).contains(&p.size.0)&&(3..=4).contains(&p.size.1)
            &&f.assets.iter().any(|a|a.role==Role::Yard&&a.ready)
            &&f.assets.iter().any(|u|u.id==p.actor&&u.ty==p.ty&&u.role==Role::Maker(p.into)&&u.ready&&u.cell==a.from.cell)
            &&f.auth.permits(p.actor,Domain::Forces)
            &&(a.post.is_some()||f.auth.permits(p.actor,Domain::Production))
            &&f.own_types.contains(&(p.actor,p.ty))
            &&f.aux_production.theater.as_ref().is_some_and(|t|t.at==f.now&&t.contacts_complete&&t.defense().is_none()
                &&t.contacts.iter().all(|c|m::distance(c.at,p.goal)>16)
                &&f.assets.iter().filter(|a|a.ready&&matches!(a.role,Role::Yard|Role::Building(Item::Refinery)))
                    .all(|a|t.cores.iter().any(|c|c.id==a.id&&c.live(f)&&m::distance(c.at,p.goal)>(if a.role==Role::Yard{24}else{16})))
                &&self.ore.iter().all(|ore|m::distance(*ore,p.goal)<=9&&t.cores.iter().all(|c|match c.role{
                    Role::Yard=>m::distance(c.at,*ore)>24,Role::Building(Item::Refinery)=>m::distance(c.at,*ore)>16,_=>true})))
            &&a.post.map_or(a.from==p.goal,|s|(1..=4).contains(&m::distance(a.from,s))&&m::distance(s,p.goal)<m::distance(a.from,p.goal))
    }
}
/// A current positive ore-and-terrain quote, not a physical MCV yet. The
/// production source is a lease anchor; the native engine chooses a factory.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Site{pub goal:Post,pub origin:Post,pub size:(u16,u16)}
#[derive(Clone,Debug)]
pub struct Recruit{
    pub at:Tick,pub source:ActorId,pub source_ty:i64,pub ty:i64,pub into:i64,pub cost:i64,
    pub site:Site,pub access:Post,pub ore:Vec<Post>,
}
impl Recruit{
    pub fn stock(&self)->u32{self.ore.iter().map(|p|p.cell).collect::<BTreeSet<_>>().len().try_into().unwrap_or(u32::MAX)}
    pub fn valid(&self,f:&HostSnapshot)->bool{
        let p=self.site;
        self.at==f.now&&f.stamp.tick==f.now&&self.cost>0&&self.ty!=0&&self.into!=0&&self.stock()>=16
            &&(3..=4).contains(&p.size.0)&&(3..=4).contains(&p.size.1)
            &&m::distance(self.access,p.goal)<=48
            &&f.assets.iter().any(|a|a.ready&&a.role==Role::Yard&&a.ty==self.into)
            &&f.assets.iter().all(|a|!matches!(a.role,Role::Maker(_)))
            &&f.assets.iter().any(|a|a.ready&&a.id==self.source&&a.ty==self.source_ty&&a.role==Role::Building(Item::Weapons))
            &&f.own_types.contains(&(self.source,self.source_ty))&&f.auth.permits(self.source,Domain::Production)
            &&f.aux_production.theater.as_ref().is_some_and(|t|t.at==f.now&&t.contacts_complete&&t.defense().is_none()
                &&t.contacts.iter().all(|c|m::distance(c.at,p.goal)>16&&!f.own_handles.contains(&c.id))
                &&f.assets.iter().filter(|a|a.ready&&matches!(a.role,Role::Yard|Role::Building(Item::Refinery)))
                    .all(|a|t.cores.iter().any(|c|c.id==a.id&&c.live(f)&&m::distance(c.at,p.goal)>(if a.role==Role::Yard{24}else{16})))
                &&self.ore.iter().all(|ore|m::distance(*ore,p.goal)<=9&&t.cores.iter().all(|c|match c.role{
                    Role::Yard=>m::distance(c.at,*ore)>24,Role::Building(Item::Refinery)=>m::distance(c.at,*ore)>16,_=>true})))
    }
}
#[derive(Clone)]
struct RecruitDuty{quote:Recruit,sent:Tick,before:Vec<i64>}
#[derive(Clone)]
struct Duty{task:TaskId,action:Action,order:Order,sent:Tick,before:Vec<ActorId>,restored:bool}
#[derive(Default)]
pub(super) struct State{plot:Option<(Plot,Tick)>,active:Option<Duty>,recruit:Option<RecruitDuty>,retry:Tick}
/// Detached observation-only record. Old task tokens may match the
/// retained Gateway; never use them against a new Coordinator.
#[derive(Default)]
pub(super) struct Recovery{deployment:Option<Duty>,recruit:Option<RecruitDuty>,retry:Tick}
impl State{
    pub(super) fn suspend(&mut self)->Recovery{
        let deployment=self.active.take().filter(|d|d.action.post.is_none()).map(|mut d|{d.restored=true;d});
        Recovery{deployment,recruit:self.recruit.take(),retry:self.retry}
    }
    pub(super) fn restore(&mut self,r:Recovery){self.active=r.deployment;self.recruit=r.recruit;self.retry=r.retry;}
}
impl Runtime{
    pub fn expansion_recruit_allowed(&self,now:Tick)->bool{
        now>=self.expansion.retry&&!self.recovered.initial_pending()&&self.expansion.active.is_none()&&self.expansion.recruit.is_none()
            &&self.expansion_plot(now).is_none()&&!self.gateway.pending(CommandScope::Vehicle)
            &&!self.service.has_lane(CommandScope::Vehicle)&&!self.theater.alarm(now)
    }
    pub(super) fn choose_maker(&self,f:&HostSnapshot,d:&District)->Option<(super::Asset,Recruit)>{
        if !f.autonomous||!self.expansion_recruit_allowed(f.now)||!self.strategy.may_expand()
            ||self.strategy.recovery_spending()||self.spending_quarantined(f)||d.vehicle!=Line::Empty
            ||!self.service.retry_due(CommandScope::Vehicle,f.now){return None;}
        let q=f.aux_production.expansion_recruit.as_ref().filter(|q|q.valid(f))?;
        let r=d.roster.as_ref()?;
        let bays=f.assets.iter().filter(|a|a.ready&&a.role==Role::Building(Item::Refinery)).count();
        if bays==0||r.mobile.iter().filter(|(id,ty,k)|matches!(k,Product::Infantry|Product::Armor)&&f.own_types.contains(&(*id,*ty))).count()<6||f.assets.iter().filter(|a|a.role==Role::Truck).count()<
            self.ore_evidence(f).map_or(bays.saturating_mul(2),|o|o.targets(bays).harvesters.max(bays.saturating_mul(2))){return None;}
        let source=Product::Maker.producer(f)?;
        if source.id!=q.source||source.ty!=q.source_ty||self.l2.holder(&Resource::Actor(source.id)).is_some(){return None;}
        let free=f.cash.saturating_sub(self.committed()).saturating_sub(self.yard_hold).saturating_sub(self.cash_cushion(f)).checked_sub(r.reserve?)?;
        if free.saturating_sub(q.cost)<7000{return None;}
        Some((source,q.clone()))
    }
    pub(super) fn expansion_ordered(&mut self,q:Recruit,f:&HostSnapshot){
        self.expansion.recruit=Some(RecruitDuty{quote:q,sent:f.now,before:f.own_handles.clone()});
    }
    pub(super) fn observe_recruit(&mut self,f:&HostSnapshot){
        let Some(d)=self.expansion.recruit.as_ref()else{return;};
        if f.now<=d.sent||f.native_line(CommandScope::Vehicle)!=Line::Empty{return;}
        let q=&d.quote;
        let mut new=f.assets.iter().filter(|a|a.ty==q.ty&&a.role==Role::Maker(q.into)&&!d.before.contains(&a.id.native)
            &&f.own_types.contains(&(a.id,a.ty)));
        if let Some(a)=new.next()&&new.next().is_none(){
            // Old source/plot quote grants no movement permission. The host
            // must now re-survey the same site from the actual new actor.
            if f.now-d.sent<=7200{
                let p=q.site;
                self.expansion.plot=Some((Plot{actor:a.id,ty:a.ty,into:q.into,goal:p.goal,origin:p.origin,size:p.size},f.now));
            }
            self.expansion.recruit=None;
        }else if !self.gateway.pending(CommandScope::Vehicle)&&!self.service.has_lane(CommandScope::Vehicle)
            &&f.now-d.sent>7200{self.expansion.recruit=None;self.expansion.retry=f.now.saturating_add(300);}
    }
    pub fn expansion_plot(&self,now:Tick)->Option<Plot>{self.expansion.plot.filter(|(_,t)|now>=*t&&now-*t<=2400).map(|(p,_)|p)}
    pub(super) fn expansion_step(&mut self,f:&HostSnapshot,allow:bool,sink:&mut impl CommandSink<Order>)->(Report,bool){
        if !f.autonomous||f.stamp.tick!=f.now{return(Report::Waiting,false);}
        let now=f.now;
        if let Some(d)=self.expansion.active.clone(){
            let a=d.action;let p=a.plot;let scope=CommandScope::Deployment(p.actor.native);
            let present=f.own_handles.contains(&p.actor.native);
            if let Some(post)=a.post{
                let arrived=now>d.sent&&f.assets.iter().any(|u|u.id==p.actor&&u.ty==p.ty&&u.cell==post.cell&&u.ready);
                let e=if arrived{Evidence::Satisfied}else if !present{Evidence::Impossible}else{Evidence::Unknown};
                if arrived{self.gateway.observe_reversible(p.actor,d.task,1,&d.order,now);}
                self.l2.observe(d.task,e,now);
                if !self.l2.task(d.task).is_some_and(|t|t.state.active()){
                    self.expansion.active=None;self.l2.cancel(d.task);
                    self.expansion.retry=now.saturating_add(if arrived{15}else{300});
                    if !arrived{self.expansion.plot=None;}
                }
                return(if arrived{Report::Observed}else{Report::Waiting},false);
            }
            // Deployment completion requires original maker absent AND a
            // genuinely new ready yard of exact type at native NW origin.
            let yard=f.assets.iter().any(|u|u.role==Role::Yard&&u.ready&&u.ty==p.into
                &&u.cell==p.origin.cell&&!d.before.contains(&u.id)&&!d.before.iter().any(|old|old.native==u.id.native));
            if now>d.sent&&!present&&yard&&self.gateway.effect(scope,d.task,&d.order,now){
                if !d.restored{self.l2.observe(d.task,Evidence::Satisfied,now);}
                self.expansion.active=None;self.expansion.plot=None;
                self.expansion.retry=now.saturating_add(1800);return(Report::Observed,false);
            }
            if now>=d.sent.saturating_add(900){self.gateway.time_out(scope);if !d.restored{self.l2.cancel(d.task);}}
            return(Report::Waiting,false);
        }
        if self.expansion.plot.is_some_and(|(_,t)|now.saturating_sub(t)>2400){self.expansion.plot=None;self.expansion.retry=now.saturating_add(300);}
        if !allow||self.recovered.initial_pending()||now<self.expansion.retry||!self.strategy.may_expand()||self.strategy.recovery_spending()
            ||self.theater.alarm(now)||f.cash.saturating_sub(self.committed())<7000{return(Report::Waiting,false);}
        let Some(q)=f.aux_production.expansion.as_ref().filter(|q|q.valid(f))else{return(Report::Waiting,false);};
        let a=q.action;let p=a.plot;
        if self.expansion_plot(now).is_some_and(|old|old!=p)||p.actor.session!=self.session
            ||self.gateway.pending(CommandScope::Deployment(p.actor.native)){return(Report::Waiting,false);}
        let order=Order::Expansion{a};let claims=a.post.map_or_else(Vec::new,|post|vec![Resource::Shared(format!("combat.post:{}",post.cell.0))]);
        let Ok(task)=self.l2.assign(TaskSpec{actor:p.actor,domain:Domain::Forces,goal:order,claims,
            deadline:now.saturating_add(if a.post.is_some(){300}else{900}),no_progress_limit:if a.post.is_some(){180}else{900}},&f.auth,now)else{return(Report::Waiting,false);};
        let proposal=Proposal{task,revision:1,actor:p.actor,domain:Domain::Forces,action:order};
        let result=if a.post.is_some(){self.gateway.submit(&self.l2,&f.auth,now,proposal,sink)}
            else{self.gateway.submit_guarded(CommandScope::Deployment(p.actor.native),&self.l2,&f.auth,now,proposal,sink)};
        if result==Submit::Submitted{
            self.expansion.plot.get_or_insert((p,now));
            self.expansion.active=Some(Duty{task,action:a,order,sent:now,before:f.assets.iter().filter(|a|a.role==Role::Yard).map(|a|a.id).collect(),restored:false});
            return(Report::Submitted,true);
        }
        self.l2.cancel(task);self.expansion.retry=now.saturating_add(180);(Report::Waiting,true)
    }
}
