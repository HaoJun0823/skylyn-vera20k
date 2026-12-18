//! M06: separate maritime, fixed-wing and ferry duties. Only current native
//! projection can nominate a command. A procurement sighting is never a target.
use super::{Asset,HostSnapshot,Order,Report,Role,Runtime};
use crate::ra2::l0::plan_policy::BuildPlanItem as Item;
use super::front::{rotation::Post,tactical::Ring};
use crate::{core::*,ra2::CellKey};
use std::collections::{BTreeMap,BTreeSet};
pub mod joint;
const MAX_ACTIVE:usize=6;
const WATCH_GAP:Tick=180;
const ORPHAN_DWELL:Tick=120;

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Kind { Sea, Sortie, Ferry }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Intent { Idle, Attack, Move, Return, Other }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TargetDomain { Land, Sea, Air }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Contact {
    pub id:i64,pub ty:i64,pub at:Post,pub hp:i64,pub domain:TargetDomain,
    pub building:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Pad {pub id:ActorId,pub ty:i64,pub at:Post}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Convoy{pub id:ActorId,pub ty:i64,pub at:Post,pub anchor:Pad}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action {
    Fire{target:Contact},
    Sail{target:Contact,post:Post},
    Launch{target:Contact,pad:Pad},
    Ferry{anchor:Pad,post:Post},
    /// Position-only positive water exploration, never a remembered target.
    Patrol{goal:Post,post:Post},
    Escort{convoy:Convoy,post:Post},
    /// Reversible native Enter at a compatible own airport.
    Recover{pad:Pad},
}
impl Action {
    pub fn kind(self)->Kind{match self{
        Self::Fire{..}|Self::Sail{..}|Self::Patrol{..}|Self::Escort{..}=>Kind::Sea,
        Self::Launch{..}|Self::Recover{..}=>Kind::Sortie,Self::Ferry{..}=>Kind::Ferry,
    }}
    pub fn post(self)->Option<Post>{match self{
        Self::Sail{post,..}|Self::Ferry{post,..}|Self::Patrol{post,..}|Self::Escort{post,..}=>Some(post),_=>None,
    }}
    pub fn target(self)->Option<Contact>{match self{
        Self::Fire{target}|Self::Sail{target,..}|Self::Launch{target,..}=>Some(target),_=>None,
    }}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Native {
    pub intent:Intent,pub target:i64,pub destination:i64,pub landed:bool,
    pub ammo:i64,pub capacity:i64,pub ready:bool,pub hp:u16,
    pub passengers:i64,pub zone:i64,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Choice {pub action:Action,pub utility:u64}
#[derive(Clone,Debug)]
pub struct Unit {
    pub id:ActorId,pub ty:i64,pub at:Post,pub kind:Kind,pub native:Native,
    /// Positive live airfield proximity, not ownership of a particular dock.
    pub pad:Option<Pad>,
    /// For loaded ferries the adapter must prove the exact own cargo count.
    pub cargo_complete:bool,
    pub cargo:Vec<(i64,i64)>,
    pub choices:Vec<Choice>,
}
#[derive(Clone,Debug,Default)]
pub struct Frame {
    pub observed_at:Tick,pub complete:bool,pub contacts:Vec<Contact>,pub units:Vec<Unit>,
}
/// Expansion is a quote for a real existing foothold, not permission to
/// build on a remote coordinate or to move an MCV through hidden terrain.
#[derive(Clone,Debug)]
pub struct RegionalOre {
    pub at:Tick,pub yard:ActorId,pub yard_ty:i64,pub product:i64,pub site:CellKey,
    pub miners:Vec<ActorId>,pub bays:Vec<ActorId>,pub lower_stock:u32,pub complete:bool,
}
impl RegionalOre {
    pub fn valid(&self,f:&HostSnapshot)->bool{
        self.at==f.now&&self.complete&&self.lower_stock>=55&&self.site.0!=0
            &&self.bays==super::service::bay_ids(&f.assets)&&!self.bays.is_empty()
            &&self.miners.len()>=2&&self.miners.iter().copied().collect::<BTreeSet<_>>().len()==self.miners.len()
            &&self.miners.iter().all(|id|f.assets.iter().any(|a|a.id==*id&&a.role==Role::Truck)
                &&f.auth.permits(*id,Domain::Forces))
            &&f.assets.iter().any(|a|a.id==self.yard&&a.ty==self.yard_ty&&a.ready&&a.role==Role::Yard
                &&f.auth.permits(a.id,Domain::Production))
            &&f.offers.iter().any(|o|o.product==self.product&&o.item==Item::Refinery&&o.cost>0)
    }
}
#[derive(Clone)]
struct Duty {
    task:TaskId,ty:i64,action:Action,order:Order,sent:Tick,
    ammo:i64,cargo:Vec<(i64,i64)>,confirmed:bool,departed:bool,
    last_sample:Option<(Post,i64,Tick)>,
}
#[derive(Clone,Copy)]
struct Watch{ty:i64,at:Post,ammo:i64,first:Tick,last:Tick}
#[derive(Clone,Copy)]
struct PatrolDuty{goal:Post,started:Tick}
#[derive(Default)]
pub(super) struct State {
    active:BTreeMap<ActorId,Duty>,
    cooldown:BTreeMap<ActorId,Tick>,
    ferry_goals:BTreeMap<ActorId,(Pad,Vec<(i64,i64)>)>,
    pub(super) joint:Option<joint::Focus>,
    patrol:BTreeMap<ActorId,PatrolDuty>,
    visited:BTreeMap<CellKey,(Post,Tick)>,
    orphan:BTreeMap<ActorId,Watch>,
    ferry_wait:BTreeMap<ActorId,Tick>,
    failed_air:BTreeMap<(i64,i64,i64),Tick>,
}
pub fn distance(a:Post,b:Post)->u16 {
    a.xy.0.abs_diff(b.xy.0).max(a.xy.1.abs_diff(b.xy.1))
}
/// Bound risk by the static upper envelope intersecting a straight segment.
/// This is current known danger only, never a certificate of flight safety.
pub fn intersects(a:Post,b:Post,c:Post,radius:i32)->bool {
    let (dx,dy)=(i64::from(b.xy.0)-i64::from(a.xy.0),i64::from(b.xy.1)-i64::from(a.xy.1));
    let (x,y)=(i64::from(c.xy.0)-i64::from(a.xy.0),i64::from(c.xy.1)-i64::from(a.xy.1));
    let len=dx*dx+dy*dy;
    let t=x*dx+y*dy;
    let r=i64::from(radius.max(0));
    if len==0||t<=0{return x*x+y*y<=r*r;}
    if t>=len{return (x-dx).pow(2)+(y-dy).pow(2)<=r*r;}
    i128::from(x*dy-y*dx).pow(2)<=i128::from(r*r)*i128::from(len)
}
/// Recovery may leave a known danger disc monotonically, but must not enter
/// any new disc or land inside one. All input dangers must be current.
pub fn escape_clear(from:Post,to:Post,h:&[(Post,i32)])->bool{
    h.iter().all(|&(p,r)|{
        if intersects(to,to,p,r){return false;}
        if !intersects(from,from,p,r){return !intersects(from,to,p,r);}
        let ax=i64::from(from.xy.0)-i64::from(p.xy.0);
        let ay=i64::from(from.xy.1)-i64::from(p.xy.1);
        let dx=i64::from(to.xy.0)-i64::from(from.xy.0);
        let dy=i64::from(to.xy.1)-i64::from(from.xy.1);
        ax*dx+ay*dy>=0
    })
}
/// Positive conservative fresh firing envelope. The native predicate for an
/// already selected target is additional, never replaced by this estimate.
pub fn fire_ring(r:Ring,from:Post,to:Post)->bool{r.contains(from.xy,to.xy)}
impl Unit {
    pub fn admissible(&self,frame:&Frame,action:Action)->bool{
        let n=self.native;
        if self.kind!=action.kind()||n.intent!=Intent::Idle||n.target!=0
            ||n.destination!=0||n.hp<(if matches!(action,Action::Recover{..}){25}else{60}){return false;}
        if let Some(c)=action.target(){
            if c.id==0||c.hp<=0||!frame.contacts.contains(&c)||c.domain==TargetDomain::Air{return false;}
        }
        match action {
            Action::Fire{..}=>n.landed&&n.ready&&n.passengers==0&&n.zone>0,
            Action::Sail{post,..}=>frame.complete&&n.landed&&n.passengers==0&&n.zone>0
                &&(1..=4).contains(&distance(self.at,post)),
            Action::Launch{pad,..}=>frame.complete&&n.landed&&n.hp>=80&&n.ready
                &&n.capacity>0&&n.ammo==n.capacity&&n.passengers==0&&self.pad==Some(pad),
            Action::Patrol{goal,post}=>frame.complete&&n.landed&&n.hp>=80&&n.passengers==0&&n.zone>0
                &&goal.cell.0!=0&&(1..=24).contains(&distance(self.at,goal))
                &&(1..=4).contains(&distance(self.at,post))&&distance(post,goal)<distance(self.at,goal),
            Action::Escort{convoy,post}=>frame.complete&&n.landed&&n.hp>=80&&n.passengers==0&&n.zone>0
                &&(6..=24).contains(&distance(self.at,convoy.at))
                &&(1..=4).contains(&distance(self.at,post))&&distance(post,convoy.at)>=3
                &&distance(post,convoy.at)<distance(self.at,convoy.at)
                &&frame.units.iter().any(|v|v.id==convoy.id&&v.ty==convoy.ty&&v.at==convoy.at
                    &&v.kind==Kind::Ferry&&v.cargo_complete&&v.native.passengers>0
                    &&v.cargo.len()==v.native.passengers as usize),
            Action::Recover{pad}=>frame.complete&&n.capacity>0&&(0..=n.capacity).contains(&n.ammo)
                &&n.passengers==0&&(!n.landed||self.pad.is_none())&&distance(self.at,pad.at)<=48,
            Action::Ferry{anchor,post}=>frame.complete&&n.landed&&n.zone>0
                &&self.cargo_complete&&n.passengers>0&&self.cargo.len()==n.passengers as usize
                &&self.cargo.iter().all(|&(id,ty)|id!=0&&ty!=0)
                &&self.cargo.iter().map(|&(id,_)|id).collect::<BTreeSet<_>>().len()==self.cargo.len()
                &&(1..=4).contains(&distance(self.at,post))
                &&distance(post,anchor.at)<distance(self.at,anchor.at),
        }
    }
}
impl Runtime {
    pub(super) fn regional_yard<'a>(&self,f:&'a HostSnapshot)->Option<&'a Asset>{
        let q=f.aux_production.regional.as_ref().filter(|q|q.valid(f))?;
        f.assets.iter().find(|a|a.id==q.yard&&self.l2.holder(&Resource::Actor(a.id)).is_none())
    }
    pub(super) fn seed_ferry_goal(&mut self,id:ActorId,anchor:Pad,cargo:(i64,i64)){
        self.mobility.ferry_goals.insert(id,(anchor,vec![cargo]));
    }
    pub(super) fn seed_ferry_manifest(&mut self,id:ActorId,anchor:Pad,cargo:Vec<(i64,i64)>){
        self.mobility.ferry_goals.insert(id,(anchor,cargo));
    }
    pub(super) fn clear_ferry_goal(&mut self,id:ActorId){self.mobility.ferry_goals.remove(&id);}
    pub fn mobility_ferry_goals(&self)->Vec<(ActorId,Pad)>{self.mobility.ferry_goals.iter().map(|(&id,(p,_))|(id,*p)).collect()}
    pub fn mobility_priority(&self)->Vec<ActorId>{self.mobility.active.keys().copied().collect()}
    pub fn mobility_watch_priority(&self,now:Tick)->Vec<ActorId>{
        self.mobility.orphan.iter().filter(|(id,w)|now>=w.last&&now-w.last<=WATCH_GAP
            &&!self.mobility.active.contains_key(*id)&&!self.mobility.cooldown.get(*id).is_some_and(|until|now<*until))
            .min_by_key(|(_,w)|w.first).map(|(&id,_)|id).into_iter().collect()
    }
    pub fn mobility_patrol_goals(&self,now:Tick)->Vec<(ActorId,Post)>{
        self.mobility.patrol.iter().filter(|(_,p)|now>=p.started&&now-p.started<=900)
            .map(|(&id,p)|(id,p.goal)).collect()
    }
    pub fn mobility_patrol_recent(&self,now:Tick)->Vec<Post>{
        self.mobility.visited.values().filter(|(_,until)|now<*until).map(|(p,_)|*p)
            .chain(self.long_game_sea_avoid(now)).collect()
    }
    /// One non-paying tactical attempt shared with the M05 ground director.
    /// An unobserved unit in a bounded review is Unknown, not dead or idle.
    pub(super) fn mobility_step(&mut self,f:&HostSnapshot,frame:&Frame,
        sink:&mut impl CommandSink<Order>)->(Report,bool){
        self.mobility_inner(f,frame,true,sink)
    }
    pub(super) fn mobility_observe(&mut self,f:&HostSnapshot,frame:&Frame,sink:&mut impl CommandSink<Order>)->Report{
        self.mobility_inner(f,frame,false,sink).0
    }
    fn mobility_inner(&mut self,f:&HostSnapshot,frame:&Frame,allow:bool,sink:&mut impl CommandSink<Order>)->(Report,bool){
        if !f.autonomous||frame.observed_at!=f.now||f.stamp.tick!=f.now||f.own_pages==0{return (Report::Waiting,false);}
        let now=f.now;
        let specialist_blocked=self.specialist_blocked();
        let focus=self.theater_focus(now);
        let joint=self.joint_focus(now);
        let protected=self.mobility_protected(f);
        let plans=self.group_plans();
        let single=self.specialist_transfer_manifest();
        let state=&mut self.mobility;
        state.cooldown.retain(|_,until|now<*until);
        state.visited.retain(|_,(_,until)|now<*until);
        state.patrol.retain(|&id,p|now.saturating_sub(p.started)<=900&&f.own_types.iter().any(|(a,_)|*a==id));
        state.failed_air.retain(|_,until|now<*until);
        state.orphan.retain(|&id,w|now.saturating_sub(w.last)<=WATCH_GAP&&f.own_types.contains(&(id,w.ty)));
        state.ferry_wait.retain(|&id,_|f.own_types.iter().any(|(a,_)|*a==id));
        // A watch needs repeated positive stationary orphan samples, not
        // mere omission from the narrow host review or a stale timeout.
        for u in &frame.units{
            let n=u.native;
            if u.kind==Kind::Sortie&&f.own_types.contains(&(u.id,u.ty))&&f.auth.permits(u.id,Domain::Forces)
                &&n.intent==Intent::Idle&&n.target==0&&n.destination==0&&(!n.landed||u.pad.is_none()){
                let fresh=state.orphan.get(&u.id).filter(|w|w.ty==u.ty&&w.at==u.at&&w.ammo==n.ammo
                    &&now>=w.last&&now-w.last<=WATCH_GAP);
                let first=fresh.map_or(now,|w|w.first);
                state.orphan.insert(u.id,Watch{ty:u.ty,at:u.at,ammo:n.ammo,first,last:now});
            }else{state.orphan.remove(&u.id);}
            if frame.complete&&u.kind==Kind::Ferry&&u.cargo_complete&&u.native.passengers>0&&u.native.intent==Intent::Idle
                &&u.choices.iter().any(|c|matches!(c.action,Action::Ferry{..})){
                state.ferry_wait.entry(u.id).or_insert(now);
            }else if frame.complete{state.ferry_wait.remove(&u.id);}
        }
        state.ferry_goals.retain(|&id,(anchor,cargo)|f.own_types.iter().any(|(a,_)|*a==id)
            &&f.assets.iter().any(|a|a.id==anchor.id&&a.ty==anchor.ty&&a.ready&&a.role==Role::Yard)
            &&frame.units.iter().find(|u|u.id==id).is_none_or(|u|!u.cargo_complete||u.cargo.as_slice()==cargo.as_slice()));
        let keys:Vec<_>=state.active.keys().copied().collect();
        let mut report=Report::Waiting;
        for id in keys {
            let Some(mut d)=state.active.get(&id).cloned()else{continue;};
            let unit=frame.units.iter().find(|u|u.id==id&&u.ty==d.ty);
            let live=f.own_types.contains(&(id,d.ty));
            // The host only adds sampled actors to Forces auth; do not treat
            // omission from a partial operation review as revocation.
            if !live || unit.is_some()&&!f.auth.permits(id,Domain::Forces){
                self.l2.cancel(d.task); state.active.remove(&id);continue;
            }
            let mut evidence=Evidence::Unknown;
            if let Some(u)=unit.filter(|_|now>d.sent){
                let n=u.native;
                let intent=match d.action{
                    Action::Fire{target}|Action::Launch{target,..}=>n.intent==Intent::Attack&&n.target==target.id,
                    Action::Sail{post,..}|Action::Ferry{post,..}|Action::Patrol{post,..}|Action::Escort{post,..}
                        =>n.intent==Intent::Move&&n.destination==post.cell.0,
                    Action::Recover{pad}=>n.intent==Intent::Return&&(n.destination==pad.id.native||n.target==pad.id.native),
                };
                let arrived=d.action.post().is_some_and(|p|p==u.at)&&n.intent==Intent::Idle
                    &&n.destination==0&&n.target==0
                    &&(!matches!(d.action,Action::Ferry{..})||u.cargo_complete&&u.cargo==d.cargo);
                let docked=matches!(d.action,Action::Recover{pad} if n.landed&&n.intent==Intent::Idle&&n.target==0&&n.destination==0
                    &&u.pad==Some(pad)&&distance(u.at,pad.at)<=4&&n.capacity>0&&n.ammo==n.capacity);
                if (intent||arrived||docked)&&!d.confirmed{
                    d.confirmed=true;
                    self.gateway.observe_reversible(id,d.task,1,&d.order,now);
                    report=Report::Observed;
                }
                evidence=match d.action{
                    Action::Launch{..}=>{
                        // Ammo consumption, actual lift-off, or native return
                        // is progress only after the task's attack was witnessed.
                        let prior=d.departed;
                        if d.confirmed&&(!n.landed||n.ammo<d.ammo||n.intent==Intent::Return){d.departed=true;}
                        let progressed=d.last_sample.is_some_and(|(at,ammo,_)|u.at!=at||n.ammo<ammo);
                        if d.departed&&n.landed&&n.intent==Intent::Idle&&n.target==0&&n.destination==0
                            &&n.capacity>0&&n.ammo==n.capacity&&u.pad.is_some()
                            &&u.pad.is_some_and(|pad|f.assets.iter().any(|a|a.id==pad.id&&a.ty==pad.ty
                                &&a.ready&&a.role==Role::Building(Item::Aircraft)&&a.cell==pad.at.cell)){
                            Evidence::Satisfied // recovered/reloaded; never target destroyed
                        }else if (d.departed||now.saturating_sub(d.sent)>=240)&&state.orphan.get(&id).is_some_and(|w|w.last==now&&now.saturating_sub(w.first)>=ORPHAN_DWELL){
                            Evidence::Impossible // failed native return; separate recovery duty may follow
                        }else if d.departed&&!prior||d.confirmed&&progressed{Evidence::Progress}else{Evidence::Pending}
                    }
                    Action::Fire{..}=>{
                        if d.confirmed&&n.intent==Intent::Idle&&n.target==0{Evidence::Satisfied}
                        else if intent{Evidence::Maintaining}else{Evidence::Pending}
                    }
                    Action::Recover{pad}=>{
                        if !f.assets.iter().any(|a|a.id==pad.id&&a.ty==pad.ty&&a.ready&&a.role==Role::Building(Item::Aircraft)){
                            Evidence::Impossible
                        }else if docked&&d.confirmed{Evidence::Satisfied}
                        else if intent{Evidence::Remaining(u64::from(distance(u.at,pad.at)))}
                        else if n.landed&&u.pad==Some(pad)&&d.last_sample.is_some_and(|(_,ammo,_)|n.ammo>ammo){Evidence::Progress}
                        else{Evidence::Pending}
                    }
                    Action::Sail{post,..}|Action::Ferry{post,..}|Action::Patrol{post,..}|Action::Escort{post,..}=>{
                        if matches!(d.action,Action::Ferry{..})&&!u.cargo_complete{
                            Evidence::Unknown // missing detailed manifest is not changed cargo
                        }else if matches!(d.action,Action::Ferry{..})&&u.cargo!=d.cargo{
                            Evidence::Impossible
                        }else if d.confirmed&&u.at==post&&n.intent==Intent::Idle&&n.destination==0&&n.target==0{
                            Evidence::Satisfied // exact observed local leg, not an entire crossing
                        }else if intent{Evidence::Remaining(u64::from(distance(u.at,post)))}
                        else{Evidence::Pending}
                    }
                };
                d.last_sample=Some((u.at,n.ammo,now));
            }
            self.l2.observe(d.task,evidence,now);
            if self.l2.task(d.task).is_some_and(|t|t.state.active()){
                state.active.insert(id,d);
            }else{
                state.active.remove(&id);
                if self.l2.task(d.task).is_some_and(|t|t.state==TaskState::Satisfied){report=Report::Observed;}
                else{self.l2.cancel(d.task);}
                if let Action::Patrol{goal,..}=d.action{
                    if evidence!=Evidence::Satisfied||unit.is_some_and(|u|distance(u.at,goal)<=1){
                        state.patrol.remove(&id);
                        if state.visited.len()>=96{
                            if let Some(k)=state.visited.iter().min_by_key(|(_,(_,until))|*until).map(|(k,_)|*k){state.visited.remove(&k);}
                        }
                        // This mark is a coordinate revisit cooldown, not claimed exploration.
                        state.visited.insert(goal.cell,(goal,now.saturating_add(if evidence==Evidence::Satisfied{900}else{450})));
                    }
                }
                if let Action::Launch{target,..}=d.action{
                    if evidence!=Evidence::Satisfied&&d.confirmed{
                        if state.failed_air.len()>=64{
                            if let Some(k)=state.failed_air.iter().min_by_key(|(_,t)|**t).map(|(k,_)|*k){state.failed_air.remove(&k);}
                        }
                        state.failed_air.insert((d.ty,target.id,target.ty),now.saturating_add(450));
                    }
                }
                // No blind repeat after a stalled/refused intent or lost sortie.
                state.cooldown.insert(id,now.saturating_add(if evidence==Evidence::Satisfied{30}else{180}));
            }
        }
        if !allow||state.active.len()>=MAX_ACTIVE{return(report,false);}
        let mut options=Vec::new();
        let mut committed_targets=BTreeMap::<(i64,i64),(usize,usize)>::new();
        for d in state.active.values(){if let Some(c)=d.action.target(){
            let n=committed_targets.entry((c.id,c.ty)).or_default();
            if d.action.kind()==Kind::Sortie{n.1+=1;}else{n.0+=1;}
        }}
        for u in &frame.units {
            if specialist_blocked.contains(&u.id.native)||u.id.session!=self.session||!f.own_types.contains(&(u.id,u.ty))||!f.auth.permits(u.id,Domain::Forces)
                ||state.active.contains_key(&u.id)||state.cooldown.contains_key(&u.id)
                ||self.l2.holder(&Resource::Actor(u.id)).is_some(){continue;}
            for &c in &u.choices{
                if !u.admissible(frame,c.action){continue;}
                let facility=match c.action{Action::Launch{pad,..}|Action::Recover{pad}=>Some((pad,Role::Building(Item::Aircraft))),
                    Action::Ferry{anchor,..}=>Some((anchor,Role::Yard)),_=>None};
                if facility.is_some_and(|(pad,role)|!f.assets.iter().any(|a|a.id==pad.id&&a.ty==pad.ty&&a.ready&&a.role==role
                    &&(role==Role::Yard||a.cell==pad.at.cell))){continue;}
                if let Action::Ferry{anchor,..}=c.action{
                    if state.ferry_goals.get(&u.id).is_some_and(|(p,cargo)|p!=&anchor||cargo!=&u.cargo){continue;}
                    // Tracked M16 convoys may never fall back to a generic
                    // nearest yard while the old anchor is missing.
                    if let Some(t)=plans.iter().find(|t|t.site.mode==super::specialist::group::Mode::Ferry&&t.site.raw==u.id.native){
                        if !t.travel||t.site.own!=Some(u.id)||t.site.ty!=u.ty||t.anchor!=Some(anchor)
                            ||t.manifest().rows()!=u.cargo{continue;}
                    }
                    if single.is_some_and(|t|t.carrier.id.native==u.id.native&&(t.carrier.id!=u.id||t.carrier.ty!=u.ty||t.anchor!=anchor||u.cargo!=vec![(t.passenger.id.native,t.passenger.ty)])){continue;}
                }
                if let Action::Escort{convoy,..}=c.action{
                    let Some(v)=frame.units.iter().find(|v|v.id==convoy.id&&v.ty==convoy.ty&&v.at==convoy.at)else{continue;};
                    if !f.own_types.contains(&(v.id,v.ty))||!f.auth.permits(v.id,Domain::Forces)
                        ||!plans.iter().any(|t|t.site.mode==super::specialist::group::Mode::Ferry&&t.travel
                            &&t.site.own==Some(v.id)&&t.site.ty==v.ty&&t.anchor==Some(convoy.anchor)
                            &&t.manifest().rows()==v.cargo)
                        ||!f.assets.iter().any(|a|a.id==convoy.anchor.id&&a.ty==convoy.anchor.ty&&a.ready&&a.role==Role::Yard)
                        ||state.active.values().any(|d|matches!(d.action,Action::Escort{convoy:old,..} if old.id==convoy.id)){continue;}
                }
                if let Action::Patrol{goal,..}=c.action{
                    if state.visited.contains_key(&goal.cell)||state.patrol.get(&u.id).is_some_and(|p|p.goal!=goal)
                        ||state.patrol.iter().any(|(id,p)|*id!=u.id&&distance(p.goal,goal)<=3){continue;}
                }
                if matches!(c.action,Action::Recover{..})
                    &&!state.orphan.get(&u.id).is_some_and(|w|w.last==now&&now.saturating_sub(w.first)>=ORPHAN_DWELL){continue;}
                if let Some(t)=c.action.target(){
                    let defense=joint.is_some_and(|j|j.mode==joint::Mode::Defense&&j.target==t);
                    if f.own_handles.contains(&t.id)||protected.contains(&t.id)&&!defense{continue;}
                    if let Some(&(sea,air))=committed_targets.get(&(t.id,t.ty)){
                        // A positive joint focus can reserve one air sortie and
                        // up to two surface hulls. Non-joint retains M06's
                        // exclusive target, not a guessed lethal damage budget.
                        if !joint.is_some_and(|j|j.target==t)
                            ||(if u.kind==Kind::Sortie{air>=1}else{sea>=2}){continue;}
                    }
                    if u.kind==Kind::Sortie&&state.failed_air.contains_key(&(u.ty,t.id,t.ty)){continue;}
                }
                if c.action.post().is_some_and(|p|frame.units.iter().any(|v|v.id!=u.id&&v.at==p)){continue;}
                let defense=c.action.target().is_some_and(|t|joint.is_some_and(|j|j.mode==joint::Mode::Defense&&j.target==t));
                let jointed=c.action.target().is_some_and(|t|joint.is_some_and(|j|j.target==t));
                let overdue=state.ferry_wait.get(&u.id).is_some_and(|at|now.saturating_sub(*at)>=180);
                let priority=if defense{0}else if matches!(c.action,Action::Recover{..}){1}
                    else if matches!(c.action,Action::Fire{..}){2}
                    else if overdue&&matches!(c.action,Action::Ferry{..}){3}
                    else if jointed||c.action.target().is_some_and(|t|focus==Some((t.id,t.ty))){4}
                    else if matches!(c.action,Action::Launch{..}|Action::Sail{..}|Action::Ferry{..}){5}
                    else if matches!(c.action,Action::Escort{..}){6}else{7};
                options.push((priority,!jointed,std::cmp::Reverse(c.utility),u.id,u,c.action));
            }
        }
        options.sort_by_key(|&(priority,not_joint,score,id,_,_)|(priority,not_joint,score,id));
        for (_,_,_,id,u,action) in options{
            let order=Order::Mobility{ty:u.ty,at:u.at.cell,action};
            let mut claims=Vec::new();
            if let Some(p)=action.post(){claims.push(Resource::Shared(format!("combat.post:{}",p.cell.0)));}
            // Do not monopolize a physical airport; the native landing system
            // owns its dock assignments. Only the sortie actor is leased.
            let Ok(task)=self.l2.assign(TaskSpec{actor:id,domain:Domain::Forces,goal:order,
                claims,deadline:now.saturating_add(if u.kind==Kind::Sortie{1800}else{360}),
                no_progress_limit:if matches!(action,Action::Recover{..}){450}else if u.kind==Kind::Sortie{1200}else{240}},&f.auth,now)else{continue;};
            let p=Proposal{task,revision:1,actor:id,domain:Domain::Forces,action:order};
            let result=self.gateway.submit(&self.l2,&f.auth,now,p,sink);
            if result==Submit::Submitted{
                if let Action::Ferry{anchor,..}=action{
                    self.mobility.ferry_goals.insert(id,(anchor,u.cargo.clone()));self.mobility.ferry_wait.remove(&id);
                }
                if let Action::Patrol{goal,..}=action{self.mobility.patrol.entry(id).or_insert(PatrolDuty{goal,started:now});}
                else if u.kind==Kind::Sea{self.mobility.patrol.remove(&id);}
                self.mobility.active.insert(id,Duty{task,ty:u.ty,action,order,sent:now,
                    ammo:u.native.ammo,cargo:u.cargo.clone(),confirmed:false,departed:false,last_sample:Some((u.at,u.native.ammo,now))});
                return (Report::Submitted,true);
            }
            self.l2.cancel(task);
            self.mobility.cooldown.insert(id,now.saturating_add(90));
            return (report,true);
        }
        (report,false)
    }
}
