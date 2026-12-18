//! M08: current local theater board, typed cross-domain priorities and
//! donor-reserved regional relief. Region labels are scheduling hints only.
use super::{HostSnapshot,Order,Report,Role,Runtime,mobility::{self as m,Contact,TargetDomain}};
use super::front::rotation::Post;
use crate::{core::*,ra2::l0::{plan_policy::BuildPlanItem as Item,strategic_board_policy::{self as board,RegionChannels,RegionTile,TileKnowledge,RegionPolicy},strategy_policy::BASE_RAID_CELLS}};
use std::collections::{BTreeMap,BTreeSet};
const RAID:u16=BASE_RAID_CELLS as u16;
const MEMORY:Tick=300;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Core {pub id:ActorId,pub ty:i64,pub at:Post,pub role:Role}
impl Core {
    pub fn important(self)->bool{matches!(self.role,Role::Yard|Role::Building(Item::Refinery|Item::Weapons))}
    pub fn live(self,f:&HostSnapshot)->bool{f.assets.iter().any(|a|a.id==self.id&&a.ty==self.ty&&a.cell==self.at.cell&&a.role==self.role&&a.ready)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Fighter{
    pub id:ActorId,pub ty:i64,pub at:Post,pub domain:TargetDomain,
    pub hp:u16,pub cost:i64,pub idle:bool,pub attacking:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Focus{pub target:Contact,pub threatened:Option<Core>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Relief{pub actor:ActorId,pub ty:i64,pub donor:Core,pub destination:Core}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Support{
    pub actor:Fighter,pub donor:Core,pub destination:Core,pub threat:Contact,pub post:Post,
}
#[derive(Clone,Debug,Default)]
pub struct Frame{
    pub at:Tick,pub contacts_complete:bool,pub fighters_complete:bool,
    pub contacts:Vec<Contact>,pub cores:Vec<Core>,pub fighters:Vec<Fighter>,pub support:Vec<Support>,pub relief:Option<Relief>,
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Force{pub members:usize,pub attacking:usize,pub points:i32}
fn region(p:Post)->(u16,u16){(p.xy.0/24,p.xy.1/24)}
impl Frame {
    pub fn force(&self)->Option<Force>{
        if !self.fighters_complete||self.fighters.iter().any(|u|u.cost<=0||u.hp>1000||u.hp==0)
            ||self.fighters.iter().map(|u|u.id).collect::<BTreeSet<_>>().len()!=self.fighters.len(){return None;}
        Some(Force{members:self.fighters.len(),attacking:self.fighters.iter().filter(|u|u.attacking).count(),
            points:self.fighters.iter().fold(0i64,|n,u|n.saturating_add(u.cost.saturating_mul(i64::from(u.hp))/1000)).clamp(0,i64::from(i32::MAX)) as i32})
    }
    pub fn regions(&self)->board::RegionSummary{
        let mut rows=BTreeMap::<(u16,u16),RegionChannels>::new();
        for c in &self.cores{rows.entry(region(c.at)).or_default().own_asset+=1;}
        for u in &self.fighters{rows.entry(region(u.at)).or_default().friendly+=1;}
        for c in &self.contacts{
            let r=rows.entry(region(c.at)).or_default();
            if c.building{r.hostile_asset+=1;}
            else if c.domain==TargetDomain::Air{r.air+=1;}
            else if c.domain==TargetDomain::Land{r.ground+=1;}
            else{r.unresolved+=1;} // naval pressure isn't a land route proof
        }
        let tiles=rows.into_iter().map(|(cell,channels)|RegionTile{cell,channels,knowledge:TileKnowledge::Visible,ore:0}).collect::<Vec<_>>();
        board::classify_regions(&tiles)
    }
    pub fn defense(&self)->Option<Focus>{
        self.cores.iter().copied().filter(|c|c.important()).flat_map(|core|
            self.contacts.iter().copied().filter(move |c|c.id!=0&&c.ty!=0&&c.hp>0&&m::distance(c.at,core.at)<=RAID)
                .map(move |target|Focus{target,threatened:Some(core)}))
            .min_by_key(|f|{let core=f.threatened.unwrap();(core.role!=Role::Yard,m::distance(core.at,f.target.at),core.id,f.target.id)})
    }
    pub fn focus(&self)->Option<Focus>{
        if let Some(f)=self.defense(){return Some(f);}
        if !self.contacts_complete||self.force()?.members<10{return None;}
        let regions=self.regions();
        self.contacts.iter().copied().filter(|c|c.building&&c.hp>0&&c.ty!=0&&c.id!=0)
            .filter_map(|c|{
                let policy=regions.regions.get(&region(c.at))?.policy;
                if matches!(policy,RegionPolicy::Hold|RegionPolicy::Contain|RegionPolicy::Scout){return None;}
                let nearby=self.fighters.iter().filter(|u|u.hp>=800&&m::distance(u.at,c.at)<=32).collect::<Vec<_>>();
                let land=nearby.iter().filter(|u|u.domain==TargetDomain::Land).count();
                if land<6||!nearby.iter().any(|u|u.domain!=TargetDomain::Land){return None;}
                Some((std::cmp::Reverse(nearby.len()),c.id,c))
            }).min_by_key(|x|(x.0,x.1)).map(|(_,_,target)|Focus{target,threatened:None})
    }
    pub fn donors(&self,destination:Core)->Vec<(Core,Fighter)>{
        if !self.contacts_complete||!self.fighters_complete{return vec![];}
        let mut out=vec![];
        for &d in &self.cores{
            if d.id==destination.id||!matches!(d.role,Role::Yard|Role::Building(Item::Weapons))
                ||!(24..=72).contains(&m::distance(d.at,destination.at))
                ||self.contacts.iter().any(|c|m::distance(c.at,d.at)<=RAID){continue;}
            let local:Vec<_>=self.fighters.iter().copied().filter(|u|u.domain==TargetDomain::Land&&u.hp>=800&&u.idle
                &&m::distance(u.at,d.at)<=12&&m::distance(u.at,destination.at)>RAID).collect();
            // Do not strip the donor: two healthy idle members remain.
            if let Some(r)=self.relief {
                if r.donor!=d||r.destination!=destination{continue;}
                let reserves=local.iter().filter(|u|u.id!=r.actor).count();
                if reserves>=2{
                    if let Some(u)=self.fighters.iter().copied().find(|u|u.id==r.actor&&u.ty==r.ty&&u.domain==TargetDomain::Land
                        &&u.hp>=800&&u.idle&&m::distance(u.at,destination.at)>RAID){out.push((d,u));}
                }
            }else if local.len()>=3{out.extend(local.into_iter().map(|u|(d,u)));}
        }
        out.sort_by_key(|(d,u)|(m::distance(u.at,destination.at),d.id,u.id));
        out
    }
    pub fn admits(&self,s:Support)->bool{
        self.defense()==Some(Focus{target:s.threat,threatened:Some(s.destination)})
            &&self.contacts_complete&&self.fighters_complete&&self.donors(s.destination).contains(&(s.donor,s.actor))
            &&(1..=4).contains(&m::distance(s.actor.at,s.post))
            &&m::distance(s.post,s.destination.at)<m::distance(s.actor.at,s.destination.at)
    }
}
#[derive(Clone,Copy)]
struct Leg{task:TaskId,s:Support,order:Order,sent:Tick}
#[derive(Default)]
pub(super) struct State {
    alarm:Option<(Tick,Focus)>,focus:Option<(Tick,Focus)>,
    force:Option<(Tick,Force)>,cohort:Vec<(ActorId,i64)>,goal:Option<(Tick,Relief)>,active:BTreeMap<ActorId,Leg>,cooldown:BTreeMap<ActorId,Tick>,
}
impl State{
    pub(super) fn observe(&mut self,f:&HostSnapshot){
        let now=f.now;
        self.alarm=self.alarm.filter(|(t,a)|now>=*t&&now-*t<=MEMORY&&a.threatened.is_some_and(|c|c.live(f)));
        self.focus=None;
        self.goal=self.goal.filter(|(at,r)|now>=*at&&now-*at<=1200&&r.donor.live(f)&&r.destination.live(f)
            &&f.own_types.contains(&(r.actor,r.ty)));
        if let Some(frame)=&f.aux_production.theater
            &&frame.at==now&&f.stamp.tick==now
            &&frame.cores.iter().all(|c|c.live(f))
            &&frame.contacts.iter().all(|c|!f.own_handles.contains(&c.id))
            &&frame.fighters.iter().all(|u|f.own_types.contains(&(u.id,u.ty))){
            if let Some(a)=frame.defense(){self.alarm=Some((now,a));}
            else if frame.contacts_complete{self.alarm=None;}
            if let Some(force)=frame.force().filter(|_|self.cohort.iter().all(|old|
                !f.own_types.contains(old)||frame.fighters.iter().any(|u|(u.id,u.ty)==*old))){
                self.force=Some((now,force));self.cohort=frame.fighters.iter().map(|u|(u.id,u.ty)).collect();
            }
            if frame.contacts_complete&&self.goal.is_some_and(|(_,r)|frame.defense().is_none_or(|a|a.threatened!=Some(r.destination))
                ||frame.contacts.iter().any(|c|m::distance(c.at,r.donor.at)<=RAID)
                ||frame.fighters.iter().any(|u|u.id==r.actor&&u.ty==r.ty&&m::distance(u.at,r.destination.at)<=RAID)){
                self.goal=None;
            }
            self.focus=frame.focus().map(|a|(now,a));
        }
    }
    pub(super) fn force(&self,now:Tick)->Option<Force>{self.force.filter(|(t,_)|now>=*t&&now-*t<=MEMORY).map(|(_,f)|f)}
    pub(super) fn new_points(&self,now:Tick)->Option<i32>{self.force.filter(|(t,_)|*t==now).map(|(_,f)|f.points)}
    pub(super) fn alarm(&self,now:Tick)->bool{self.alarm.is_some_and(|(t,_)|now>=t&&now-t<=MEMORY)}
    fn focus(&self,now:Tick)->Option<Focus>{self.focus.filter(|(t,_)|*t==now).map(|(_,f)|f)}
}
impl Runtime{
    pub fn theater_focus(&self,now:Tick)->Option<(i64,i64)>{
        self.joint_focus(now).filter(|f|f.mode!=super::mobility::joint::Mode::SeaControl).map(|f|(f.target.id,f.target.ty))
            .or_else(||self.theater.focus(now).map(|f|(f.target.id,f.target.ty)))
    }
    pub fn theater_relief(&self,now:Tick)->Option<Relief>{self.theater.goal.filter(|(t,_)|now>=*t&&now-*t<=1200).map(|(_,r)|r)}
    pub fn theater_priority(&self)->Vec<ActorId>{self.theater.active.keys().copied().chain(self.theater.goal.iter().map(|(_,r)|r.actor)).collect()}
    pub(super) fn theater_step(&mut self,f:&HostSnapshot,frame:&Frame,allow:bool,sink:&mut impl CommandSink<Order>)->(Report,bool){
        if !f.autonomous||frame.at!=f.now||f.stamp.tick!=f.now{return(Report::Waiting,false);}
        let now=f.now;
        let blocked=self.specialist_blocked();
        let state=&mut self.theater;
        let mut report=Report::Waiting;
        state.cooldown.retain(|_,t|now<*t);
        for (&id,&leg) in &state.active.clone(){
            let s=leg.s;
            let u=frame.fighters.iter().find(|u|u.id==id&&u.ty==s.actor.ty);
            let present=f.own_types.contains(&(id,s.actor.ty));
            let arrived=now>leg.sent&&u.is_some_and(|u|u.at==s.post&&u.idle);
            let evidence=if !present||!s.destination.live(f){Evidence::Impossible}
                else if arrived{Evidence::Satisfied}else if let Some(u)=u{Evidence::Remaining(u64::from(m::distance(u.at,s.post)))}else{Evidence::Unknown};
            if arrived&&evidence==Evidence::Satisfied{
                self.gateway.observe_reversible(id,leg.task,1,&leg.order,now);
                report=Report::Observed;
            }
            self.l2.observe(leg.task,evidence,now);
            if !self.l2.task(leg.task).is_some_and(|t|t.state.active()){
                state.active.remove(&id);self.l2.cancel(leg.task);
                state.cooldown.insert(id,now.saturating_add(if arrived{30}else{180}));
                if !arrived{state.goal=None;}
            }
        }
        if !allow||!state.active.is_empty(){return(report,false);} // one regional leg at a time
        for &s in &frame.support{
            let id=s.actor.id;
            if !frame.admits(s)||!s.donor.live(f)||!s.destination.live(f)||!f.own_types.contains(&(id,s.actor.ty))
                ||!f.auth.permits(id,Domain::Forces)||id.session!=self.session||blocked.contains(&id.native)
                ||f.own_handles.contains(&s.threat.id)
                ||frame.fighters.iter().filter(|u|u.id!=id&&u.domain==TargetDomain::Land&&u.hp>=800&&u.idle
                    &&m::distance(u.at,s.donor.at)<=12&&m::distance(u.at,s.destination.at)>RAID
                    &&f.auth.permits(u.id,Domain::Forces)&&!blocked.contains(&u.id.native)
                    &&self.l2.holder(&Resource::Actor(u.id)).is_none()).count()<2
                ||state.cooldown.contains_key(&id)||self.l2.holder(&Resource::Actor(id)).is_some(){continue;}
            let order=Order::RegionalSupport{s};
            let Ok(task)=self.l2.assign(TaskSpec{actor:id,domain:Domain::Forces,goal:order,
                claims:vec![Resource::Shared(format!("combat.post:{}",s.post.cell.0))],
                deadline:now.saturating_add(300),no_progress_limit:180},&f.auth,now)else{continue;};
            let p=Proposal{task,revision:1,actor:id,domain:Domain::Forces,action:order};
            if self.gateway.submit(&self.l2,&f.auth,now,p,sink)==Submit::Submitted{
                state.goal.get_or_insert((now,Relief{actor:id,ty:s.actor.ty,donor:s.donor,destination:s.destination}));
                state.active.insert(id,Leg{task,s,order,sent:now});return(Report::Submitted,true);
            }
            self.l2.cancel(task);state.cooldown.insert(id,now.saturating_add(90));return(report,true);
        }
        (report,false)
    }
}
