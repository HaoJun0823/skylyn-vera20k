//! M16 bounded, exclusive group transfers. The native garrison event's value
//! is occupant count, NOT passenger Size. Events alone are never completion.
use super::{Identity,Kind,Intent,Actor,Choice,Action,Transfer,TransferEvent,own,anchor_live};
use super::super::{Runtime,HostSnapshot,Order,Report};
use super::super::front::rotation::Post;
use super::super::mobility::{Pad,distance};
use crate::core::*;
use std::collections::BTreeMap;

pub const MAX:usize=3;
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Mode{Garrison,Ferry}
impl Mode{
    pub fn scope(self)->CommandScope{match self{
        Self::Garrison=>CommandScope::SpecialistGarrison,Self::Ferry=>CommandScope::SpecialistConvoy}}
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Manifest(pub [Option<(i64,i64)>;MAX]);
impl Manifest{
    pub fn new(mut rows:Vec<(i64,i64)>)->Option<Self>{
        if rows.len()>MAX||rows.iter().any(|&(r,t)|r==0||t==0){return None;}
        rows.sort_unstable();
        if rows.windows(2).any(|w|w[0].0==w[1].0){return None;}
        let mut m=Self::default();
        for (i,row) in rows.into_iter().enumerate(){m.0[i]=Some(row);}
        Some(m)
    }
    pub fn rows(self)->Vec<(i64,i64)>{self.0.into_iter().flatten().collect()}
    pub fn len(self)->usize{self.0.iter().flatten().count()}
    pub fn valid(self)->bool{Self::new(self.rows())==Some(self)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Site{
    pub mode:Mode,pub raw:i64,pub ty:i64,pub owner:i64,pub at:Post,pub own:Option<ActorId>,
    pub hp:u16,pub cargo:Option<Manifest>,pub space:i64,
}
impl Site{
    fn same(self,b:Self)->bool{self.mode==b.mode&&self.raw==b.raw&&self.ty==b.ty
        &&(self.mode==Mode::Ferry||self.at==b.at)}
    fn valid(self,f:&HostSnapshot)->bool{
        self.raw!=0&&self.ty!=0&&self.owner!=0&&(1..=100).contains(&self.hp)
        &&match self.own{
            Some(id)=>id.native==self.raw&&own(f,Identity{id,ty:self.ty})
                &&self.cargo.is_some_and(|m|m.valid())&&self.space>=0,
            None=>self.mode==Mode::Garrison&&!f.own_handles.contains(&self.raw)
                &&self.cargo.is_none()&&self.space==-1,
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Quote{pub site:Site,pub anchor:Option<Pad>,pub want:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Plan{
    pub site:Site,pub anchor:Option<Pad>,pub members:[Option<Identity>;MAX],
    pub want:u8,pub started:Tick,pub travel:bool,
}
impl Plan{
    pub fn manifest(self)->Manifest{
        Manifest::new(self.members.into_iter().flatten().map(|m|(m.id.native,m.ty)).collect())
            .expect("group members are unique and bounded")
    }
}
/// Current quote for diverting a traveling exact manifest after the old
/// yard identity is positively absent from the complete own census.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Diversion{pub site:Site,pub from:Pad,pub to:Pad,pub manifest:Manifest}
#[derive(Clone,Debug,Default)]
pub struct Frame{pub sites:Vec<Site>,pub diversions:Vec<Diversion>}
impl Diversion{
    pub fn admissible(self,f:&HostSnapshot,t:Plan,site:Site)->bool{
        t.site.mode==Mode::Ferry&&t.travel&&t.anchor==Some(self.from)&&self.site==site
            &&site.same(t.site)&&site.valid(f)&&site.own==t.site.own&&site.hp>=60
            &&site.cargo==Some(self.manifest)&&t.manifest()==self.manifest
            &&self.manifest.len()>0&&self.from.id.native!=self.to.id.native
            &&f.own_pages>0&&!f.own_types.iter().any(|(id,ty)|id.native==self.from.id.native&&*ty==self.from.ty)
            &&distance(site.at,self.to.at)<=32&&anchor_live(f,self.to)
            &&f.own_types.contains(&(self.to.id,self.to.ty))
    }
}
#[derive(Clone,Copy)]
struct Pending{
    q:Choice,order:Order,task:TaskId,peer:Option<TaskId>,sent:Tick,
    events:u8,last_event:Option<Tick>,zero_seen:bool,restored:bool,timed_out:bool,members:[Option<Identity>;MAX],
}
#[derive(Default)]
pub(super) struct State{
    pending:BTreeMap<Mode,Pending>,
    trips:BTreeMap<Mode,Plan>,
    retry:BTreeMap<i64,Tick>,
}
impl State{
    pub(super) fn suspend(&mut self)->Self{
        let mut old=std::mem::take(self);
        for p in old.pending.values_mut(){p.restored=true;}
        old
    }
    pub(super) fn event(&mut self,e:TransferEvent)->bool{
        let mode=if e.garrison{Mode::Garrison}else{Mode::Ferry};
        let Some(p)=self.pending.get_mut(&mode)else{return false;};
        if e.at<p.sent||e.at>p.sent.saturating_add(1200){return false;}
        let (q,enter)=match p.q.action{
            Action::GroupBoard{q}=>(q,true),Action::GroupUnload{q}=>(q,false),_=>return false};
        if e.carrier!=q.site.raw{return false;}
        if enter{
            if e.kind!=Transfer::Entered||e.passenger!=p.q.who.id.native{return false;}
            let expected=if mode==Mode::Garrison{p.members.iter().flatten().count() as i64}else{1};
            if e.space!=expected{return false;}
            p.events|=1;p.last_event=Some(p.last_event.map_or(e.at,|at|at.max(e.at)));true
        }else{
            if e.kind!=Transfer::Exited||(mode==Mode::Ferry&&e.space!=1)
                ||(mode==Mode::Garrison&&!(0..MAX as i64).contains(&e.space)){return false;}
            let Some(i)=p.members.iter().position(|m|m.is_some_and(|m|m.id.native==e.passenger))else{return false;};
            p.events|=1<<i;p.zero_seen|=e.space==0;
            p.last_event=Some(p.last_event.map_or(e.at,|at|at.max(e.at)));true
        }
    }
    pub(super) fn due(&self)->bool{!self.pending.is_empty()||!self.trips.is_empty()}
    pub(super) fn blocked(&self)->Vec<i64>{
        let mut out=Vec::new();
        for p in self.pending.values(){
            out.push(p.q.who.id.native);
            if let Action::GroupBoard{q}|Action::GroupUnload{q}=p.q.action{out.push(q.site.raw);}
            out.extend(p.members.iter().flatten().map(|m|m.id.native));
        }
        for t in self.trips.values(){
            if t.site.mode==Mode::Garrison||!t.travel{out.push(t.site.raw);}
        }
        out.sort_unstable();out.dedup();out
    }
    pub(super) fn interests(&self)->Vec<i64>{
        let mut out=self.blocked();
        for t in self.trips.values(){out.push(t.site.raw);out.extend(t.members.iter().flatten().map(|m|m.id.native));}
        out.sort_unstable();out.dedup();out
    }
    fn plans(&self)->Vec<Plan>{self.trips.values().copied().collect()}
    fn sites(&self)->Vec<Site>{
        let mut rows:Vec<_>=self.trips.values().map(|t|t.site).collect();
        for p in self.pending.values(){
            if let Action::GroupBoard{q}|Action::GroupUnload{q}=p.q.action{if !rows.iter().any(|s|s.same(q.site)){rows.push(q.site);}}
        }
        rows
    }
}
fn members_manifest(m:[Option<Identity>;MAX])->Option<Manifest>{
    Manifest::new(m.into_iter().flatten().map(|m|(m.id.native,m.ty)).collect())
}
fn adjacent(a:Post,b:Post)->bool{u32::from(a.xy.0.abs_diff(b.xy.0))+u32::from(a.xy.1.abs_diff(b.xy.1))==1}
fn current_member(a:&Actor,m:Identity,f:&HostSnapshot,at:Post,radius:u16)->bool{
    a.who.id.native==m.id.native&&a.who.ty==m.ty&&a.who.id!=m.id&&a.hp>0&&own(f,a.who)&&distance(a.at,at)<=radius
}
impl Runtime{
    pub fn group_plans(&self)->Vec<Plan>{self.specialist.groups.plans()}
    pub fn group_sites(&self)->Vec<Site>{self.specialist.groups.sites()}
    pub(super) fn observe_groups(&mut self,f:&HostSnapshot,frame:&super::Frame)->Report{
        let now=f.now;let mut report=Report::Waiting;
        self.specialist.groups.retry.retain(|_,t|now<*t);
        for mode in [Mode::Garrison,Mode::Ferry]{
            let Some(mut p)=self.specialist.groups.pending.get(&mode).copied()else{continue;};
            if now<=p.sent{continue;}
            let (q,enter)=match p.q.action{
                Action::GroupBoard{q}=>(q,true),Action::GroupUnload{q}=>(q,false),_=>continue};
            let site=frame.groups.sites.iter().find(|s|s.same(q.site)&&s.valid(f)
                &&s.at==q.site.at&&(p.restored||q.site.own.is_none()||s.own==q.site.own
                    ||!enter&&mode==Mode::Garrison&&s.own.is_none()));
            let Some(expected)=members_manifest(p.members)else{continue;};
            let done=p.last_event.is_some_and(|at|at<=now)&&if enter{
                p.events==1&&p.members.iter().flatten().all(|m|!f.own_handles.contains(&m.id.native))
                    &&site.is_some_and(|s|s.own.is_some()&&s.cargo==Some(expected))
            }else{
                let mask=(1u8<<expected.len())-1;
                p.events==mask&&site.is_some_and(|s|s.cargo==Some(Manifest::default())
                    ||mode==Mode::Garrison&&s.own.is_none()&&p.zero_seen)
                    &&p.members.iter().flatten().all(|m|frame.actors.iter().any(|a|current_member(a,*m,f,q.site.at,6)))
            };
            if done&&self.gateway.effect(mode.scope(),p.task,&p.order,now){
                if !p.restored{
                    self.l2.observe(p.task,Evidence::Satisfied,now);self.l2.cancel(p.task);
                    if let Some(peer)=p.peer{self.l2.cancel(peer);}
                }
                self.specialist.groups.pending.remove(&mode);
                if enter{
                    let started=self.specialist.groups.trips.get(&mode).map_or(now,|t|t.started);
                    if let Some(site)=site{
                        self.specialist.groups.trips.insert(mode,Plan{site:*site,anchor:q.anchor,members:p.members,
                            want:q.want,started,travel:false});
                    }
                }else{
                    self.specialist.groups.trips.remove(&mode);
                    if let Some(id)=q.site.own{self.clear_ferry_goal(id);}
                    if let Some(id)=site.and_then(|s|s.own){self.clear_ferry_goal(id);}
                    self.specialist.groups.retry.insert(q.site.raw,now.saturating_add(600));
                }
                report=Report::Observed;
            }else{
                if !p.timed_out&&now.saturating_sub(p.sent)>=900{
                    self.gateway.time_out(mode.scope());p.timed_out=true;
                    if !p.restored{self.l2.cancel(p.task);if let Some(peer)=p.peer{self.l2.cancel(peer);}}
                }
                self.specialist.groups.pending.insert(mode,p);
            }
        }
        // No new identity or ferry lease is restored from a remembered raw.
        // Rebind only against the positive current own manifest and anchor.
        for mode in [Mode::Garrison,Mode::Ferry]{
            if self.specialist.groups.pending.contains_key(&mode){continue;}
            let Some(mut t)=self.specialist.groups.trips.get(&mode).copied()else{continue;};
            if !f.own_types.iter().any(|(id,ty)|id.native==t.site.raw&&*ty==t.site.ty){
                self.specialist.groups.trips.remove(&mode);
                if let Some(id)=t.site.own{self.clear_ferry_goal(id);}
                continue; // lost site is abandonment, NOT delivery
            }
            let Some(site)=frame.groups.sites.iter().find(|s|s.same(t.site)&&s.own.is_some()&&s.valid(f))else{continue;};
            if site.cargo!=Some(t.manifest()){
                // A positively changed group is no longer exclusively ours.
                self.specialist.groups.trips.remove(&mode);
                if let Some(id)=t.site.own{self.clear_ferry_goal(id);}
                continue;
            }
            if mode==Mode::Ferry{
                let anchor=if let Some(a)=t.anchor.and_then(|a|super::rebound_anchor(f,a)){a}
                    else if frame.complete&&let Some(q)=frame.groups.diversions.iter().find(|q|q.admissible(f,t,*site))
                        &&site.own.is_some_and(|id|self.l2.holder(&Resource::Actor(id)).is_none()){
                        // Change only the destination. Preserve every manifest
                        // member, travel state, and original start tick.
                        q.to
                    }else{continue;};
                let Some(id)=site.own else{continue;};
                t.anchor=Some(anchor);
                if t.travel||t.manifest().len()>=usize::from(t.want)||now.saturating_sub(t.started)>=240{
                    t.travel=true;
                    self.seed_ferry_manifest(id,anchor,t.manifest().rows());
                }
            }
            t.site=*site;self.specialist.groups.trips.insert(mode,t);
        }
        report
    }
    pub(super) fn group_step(&mut self,f:&HostSnapshot,frame:&super::Frame,sink:&mut impl CommandSink<Order>)->(Report,bool){
        if !frame.complete||!self.specialist.enabled{return(Report::Waiting,false);}
        // Existing M07 transport and group convoys must never operate on the
        // same carrier or passenger. Both share the regular actor arbiter.
        let blocked=self.specialist_base_blocked();
        let mut choices:Vec<_>=frame.choices.iter().copied().filter(|c|matches!(c.action,Action::GroupBoard{..}|Action::GroupUnload{..})).collect();
        choices.sort_by_key(|q|(std::cmp::Reverse(q.utility),q.who.id));
        for c in choices{
            let (q,enter)=match c.action{Action::GroupBoard{q}=>(q,true),Action::GroupUnload{q}=>(q,false),_=>continue};
            let mode=q.site.mode;let scope=mode.scope();
            if c.who.id.session!=self.session||!own(f,c.who)||blocked.contains(&c.who.id.native)
                ||blocked.contains(&q.site.raw)||!q.site.valid(f)||!frame.groups.sites.contains(&q.site)
                ||self.gateway.pending(scope)||self.specialist.groups.retry.contains_key(&q.site.raw)
                ||self.specialist.groups.pending.contains_key(&mode)||!(1..=MAX as u8).contains(&q.want)
                ||self.specialist.groups.pending.iter().any(|(m,p)|*m!=mode
                    &&(p.q.who.id.native==c.who.id.native||p.q.who.id.native==q.site.raw
                        ||p.members.iter().flatten().any(|a|a.id.native==c.who.id.native)
                        ||matches!(p.q.action,Action::GroupBoard{q:old}|Action::GroupUnload{q:old}
                            if old.site.raw==q.site.raw||old.site.raw==c.who.id.native)))
                ||self.specialist.groups.trips.values().any(|t|t.site.mode!=mode
                    &&(t.site.raw==q.site.raw||t.members.iter().flatten().any(|m|m.id.native==c.who.id.native)))
                ||self.specialist_transfer_manifest().is_some_and(|t|t.carrier.id.native==q.site.raw
                    ||t.passenger.id.native==c.who.id.native){continue;}
            let old=self.specialist.groups.trips.get(&mode).copied();
            let mut members=old.map_or([None;MAX],|t|t.members);
            if enter{
                let Some(a)=frame.actor(c.who)else{continue;};
                if a.at!=c.at||a.intent!=Intent::Idle||a.target!=0||a.destination!=0||a.hp<80||q.site.hp<80
                    ||c.who.id.native==q.site.raw||if mode==Mode::Garrison{a.kind!=Kind::Infantry||q.anchor.is_some()||distance(a.at,q.site.at)>4}
                        else{!matches!(a.kind,Kind::Infantry|Kind::Engineer|Kind::Spy)||!adjacent(a.at,q.site.at)
                            ||q.anchor.is_none_or(|p|!anchor_live(f,p))}{continue;}
                if let Some(t)=old{
                    if !t.site.same(q.site)||t.site.own!=q.site.own||t.anchor!=q.anchor||t.travel
                        ||q.want!=t.want||t.manifest().len()>=usize::from(t.want)
                        ||q.site.cargo!=Some(t.manifest())||q.site.space<1{continue;}
                }else if q.site.own.is_some()&&(q.site.cargo!=Some(Manifest::default())||q.site.space<1
                    ||i64::from(q.want)>q.site.space
                    ||mode==Mode::Ferry&&(q.site.space<2||q.want<2
                        ||frame.actors.iter().filter(|a|matches!(a.kind,Kind::Infantry|Kind::Engineer|Kind::Spy)
                            &&own(f,a.who)&&!blocked.contains(&a.who.id.native)&&a.hp>=80&&a.intent==Intent::Idle
                            &&a.target==0&&a.destination==0&&adjacent(a.at,q.site.at)).count()<2))
                    ||q.site.own.is_none()&&mode!=Mode::Garrison{continue;}
                if members.iter().flatten().any(|m|m.id.native==c.who.id.native){continue;}
                let Some(slot)=members.iter_mut().find(|m|m.is_none())else{continue;};*slot=Some(c.who);
            }else{
                let Some(t)=old else{continue;};
                if !t.site.same(q.site)||t.site.own!=q.site.own||q.site.own!=Some(c.who.id)||q.site.ty!=c.who.ty
                    ||c.at!=q.site.at||q.anchor!=t.anchor||q.want!=t.want||q.site.cargo!=Some(t.manifest())
                    ||if mode==Mode::Ferry{!t.travel||q.anchor.is_none_or(|a|a.at!=q.site.at||!anchor_live(f,a))}
                        else{q.site.hp>60||q.site.hp<25}{continue;}
            }
            let order=Order::Specialist{who:c.who,at:c.at.cell,action:c.action};
            let mut specs=vec![TaskSpec{actor:c.who.id,domain:Domain::Forces,goal:order,
                claims:vec![Resource::Shared(format!("specialist.target:{}",q.site.raw))],
                deadline:f.now.saturating_add(1200),no_progress_limit:1200}];
            if enter{if let Some(id)=q.site.own{
                specs.push(TaskSpec{actor:id,domain:Domain::Forces,goal:order,claims:vec![],
                    deadline:f.now.saturating_add(1200),no_progress_limit:1200});
            }}
            let Ok(ids)=self.l2.assign_batch(specs,&f.auth,f.now)else{continue;};
            let task=ids[0];
            let result=self.submit_order(Proposal{actor:c.who.id,task,revision:1,domain:Domain::Forces,action:order},f,sink);
            if result==Submit::Submitted{
                self.specialist.groups.pending.insert(mode,Pending{q:c,order,task,peer:ids.get(1).copied(),
                    sent:f.now,events:0,last_event:None,zero_seen:false,restored:false,timed_out:false,members});
                return(Report::Submitted,true);
            }
            for id in ids{self.l2.cancel(id);}
            self.specialist.groups.retry.insert(q.site.raw,f.now.saturating_add(90));
            return(Report::Waiting,true);
        }
        (Report::Waiting,false)
    }
}
