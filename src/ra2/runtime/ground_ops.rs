//! M14: observational ground-control review, safe pose toggles, and bounded
//! danger-directed displacement. Native projectile and mind-control ownership
//! are not inferred from damage or from the presence of a special weapon.
use super::{HostSnapshot,Order,Report,Runtime,front::{Contact,rotation::Post,tactical::Victim}};
use crate::core::*;
use std::collections::BTreeMap;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Intent { Guard, Sleep, Move, AttackMove, Attack, Transition, Other }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Actor {
    pub id:ActorId,pub ty:i64,pub at:Post,pub hp:u16,
    pub mission:Intent,pub target:i64,pub destination:i64,
    pub moving:bool,pub deployed:bool,pub controllable:bool,
    /// Positive capability + current ordinary deployed weapon match.
    pub pose_capable:bool,pub deploy_target:Option<Victim>,
    /// Complete current land/air/sea scan, no visible enemy within dead band.
    pub quiet:bool,
}
impl Actor {
    pub fn stationary(self)->bool{!self.moving&&self.destination==0}
    pub fn stable_pose(self)->bool{self.stationary()&&matches!(self.mission,Intent::Guard|Intent::Sleep|Intent::Attack)}
    pub fn idle(self)->bool{self.stationary()&&self.target==0&&matches!(self.mission,Intent::Guard|Intent::Sleep)}
    pub fn guardable(self)->bool{self.controllable&&!self.deployed&&!self.moving
        &&matches!(self.mission,Intent::Sleep|Intent::Move|Intent::AttackMove|Intent::Attack)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PoseQuote {
    pub tick:Tick,pub actor:ActorId,pub ty:i64,pub at:Post,
    pub before:bool,pub target:Option<Victim>,
}
impl PoseQuote {
    pub fn desired(self)->bool{!self.before}
    pub fn consistent(self,row:Actor)->bool{
        row.id==self.actor&&row.ty==self.ty&&row.at==self.at&&row.deployed==self.before
            &&row.controllable&&row.pose_capable&&row.idle()
            &&if self.desired(){row.hp>600&&self.target.is_some()&&row.deploy_target==self.target}
                else{self.target.is_none()&&row.quiet}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Hazard {
    pub contact:Contact,
    /// Outer rule envelope in cells, not a native invulnerability or hit fact.
    pub radius:u16,
    pub special:bool,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct DangerReview {
    pub actor:ActorId,pub ty:i64,pub origin:Post,pub hazards:Vec<Hazard>,pub posts:Vec<Post>,
}
fn dist(a:(u16,u16),b:(u16,u16))->u16{a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))}
impl DangerReview{
    pub fn urgent(&self)->Option<Contact>{
        self.hazards.iter().filter(|h|h.special&&h.radius>0&&dist(self.origin.xy,h.contact.xy)<=h.radius)
            .min_by_key(|h|(i32::from(dist(self.origin.xy,h.contact.xy))-i32::from(h.radius),h.contact.target))
            .map(|h|h.contact)
    }
    /// Every intermediate cell and diagonal corner must not enter a new
    /// modeled envelope or get closer to a currently covering threat.
    pub fn legal(&self,source:Contact,post:Post)->bool{
        if self.urgent()!=Some(source)||!self.posts.contains(&post)||post.cell.0==0{return false;}
        let start=self.origin.xy;let (dx,dy)=(i32::from(post.xy.0)-i32::from(start.0),i32::from(post.xy.1)-i32::from(start.1));
        let len=dx.abs().max(dy.abs());
        if !(1..=4).contains(&len)||(dx!=0&&dy!=0&&dx.abs()!=dy.abs())
            ||dist(post.xy,source.xy)<=dist(start,source.xy){return false;}
        let ok=|x:i32,y:i32|{
            let (Ok(x),Ok(y))=(u16::try_from(x),u16::try_from(y))else{return false;};
            self.hazards.iter().all(|h|{
                let d0=dist(start,h.contact.xy);let d=dist((x,y),h.contact.xy);
                if d0<=h.radius{d>=d0}else{d>h.radius}
            })
        };
        let (sx,sy)=(dx.signum(),dy.signum());
        (1..=len).all(|i|{
            let (x,y)=(i32::from(start.0)+i*sx,i32::from(start.1)+i*sy);
            ok(x,y)&&(sx==0||sy==0||ok(x-sx,y)&&ok(x,y-sy))
        })
    }
    pub fn choose(&self,mut allowed:impl FnMut(Post)->bool)->Option<(Contact,Post)>{
        let source=self.urgent()?;
        let p=self.posts.iter().copied().filter(|p|allowed(*p)&&self.legal(source,*p))
            .min_by_key(|p|(self.hazards.iter().filter(|h|dist(p.xy,h.contact.xy)<=h.radius).count(),
                std::cmp::Reverse(dist(p.xy,source.xy)),p.cell))?;
        Some((source,p))
    }
}
#[derive(Clone,Debug,Default)]
pub struct Frame {pub at:Tick,pub scene:bool,pub actors:Vec<Actor>,pub danger:Vec<DangerReview>}
impl Frame {
    pub fn actor(&self,id:ActorId,ty:i64)->Option<Actor>{self.actors.iter().find(|a|a.id==id&&a.ty==ty).copied()}
}
#[derive(Clone,Copy)]
pub(super) struct PendingPose {pub q:PoseQuote,task:TaskId,sent:Tick,pub detached:bool}
#[derive(Default)]
pub(super) struct State{quiet:BTreeMap<ActorId,(i64,Post,Tick,Tick)>,cooldown:BTreeMap<ActorId,Tick>}
impl Runtime{
    pub fn pose_interests(&self)->Vec<PoseQuote>{self.recovered.poses.values().map(|p|p.q).collect()}
    pub(super) fn observe_poses(&mut self,f:&HostSnapshot)->bool{
        let Some(frame)=f.aux_production.ground_ops.as_ref().filter(|g|g.at==f.now&&f.stamp.tick==f.now&&f.own_pages>0)else{
            self.ground_ops.quiet.retain(|_,(_,_,_,last)|f.now>=*last&&f.now-*last<=150);return false;
        };
        let mut observed=false;
        self.ground_ops.cooldown.retain(|_,until|f.now<*until);
        if frame.scene{
        let old=std::mem::take(&mut self.ground_ops.quiet);
        for a in &frame.actors{
            if !a.quiet||!a.pose_capable||!a.deployed||!a.idle()||!a.controllable
                ||!f.auth.permits(a.id,Domain::Forces)||!f.own_types.contains(&(a.id,a.ty)){continue;}
            let since=old.get(&a.id).filter(|(ty,at,_,last)|*ty==a.ty&&*at==a.at&&f.now>=*last&&f.now-*last<=150)
                .map_or(f.now,|(_,_,since,_)|*since);
            self.ground_ops.quiet.insert(a.id,(a.ty,a.at,since,f.now));
        }
        }else{self.ground_ops.quiet.retain(|_,(_,_,_,last)|f.now>=*last&&f.now-*last<=150);}
        let mut done=vec![];
        for (&raw,p) in &self.recovered.poses{
            let scope=CommandScope::InfantryPose(raw);
            let order=Order::InfantryPose{q:p.q};
            if !f.complete_after(p.sent)||!self.gateway.pending_attempt(scope)
                .is_some_and(|a|a.task==p.task&&a.action==order&&a.tick==p.sent){continue;}
            // Native Unload is a transition; Deployed alone is not stable.
            let witness=frame.actors.iter().find(|a|a.id.native==raw&&a.ty==p.q.ty
                &&(p.detached||a.id==p.q.actor)&&a.at==p.q.at&&a.pose_capable
                &&a.deployed==p.q.desired()&&a.stable_pose()
                &&f.own_types.contains(&(a.id,a.ty))&&f.own_handles.contains(&raw));
            if let Some(a)=witness&&self.gateway.effect(scope,p.task,&order,f.now){
                if !p.detached&&p.q.actor.session==self.session{
                    self.l2.observe(p.task,Evidence::Satisfied,f.now);self.l2.cancel(p.task);
                }
                self.ground_ops.cooldown.insert(a.id,f.now.saturating_add(180));
                self.ground_ops.quiet.remove(&a.id);done.push(raw);observed=true;
            }else if f.now.saturating_sub(p.sent)>=600{
                self.gateway.time_out(scope);if !p.detached{self.l2.cancel(p.task);}
                // No blind opposite toggle on timeout or missing animation.
            }
        }
        for raw in done{self.recovered.poses.remove(&raw);}
        observed
    }
    pub(super) fn start_pose(&mut self,f:&HostSnapshot,sink:&mut impl CommandSink<Order>)->Report{
        if !f.autonomous||f.stamp.tick!=f.now||f.own_pages==0||self.recovered.poses.len()>=8{return Report::Waiting;}
        let Some(frame)=f.aux_production.ground_ops.as_ref().filter(|g|g.at==f.now&&g.scene)else{return Report::Waiting;};
        let Some(front)=f.front.as_ref()else{return Report::Waiting;};
        // A positive immediately escapable special hazard precedes routine pose.
        if frame.danger.iter().any(|d|d.choose(|_|true).is_some()){return Report::Waiting;}
        for a in frame.actors.iter().copied(){
            if !a.pose_capable||!a.idle()||!a.controllable||!f.auth.permits(a.id,Domain::Forces)
                ||!f.own_types.contains(&(a.id,a.ty))||!f.own_handles.contains(&a.id.native)
                ||self.ground_ops.cooldown.contains_key(&a.id)||self.gateway.pending(CommandScope::InfantryPose(a.id.native))
                ||self.l2.holder(&Resource::Actor(a.id)).is_some()||self.specialist_blocked().contains(&a.id.native){continue;}
            if a.deployed&&!self.ground_ops.quiet.get(&a.id).is_some_and(|(_,_,since,last)|*last==f.now&&f.now.saturating_sub(*since)>=180){continue;}
            let q=PoseQuote{tick:f.now,actor:a.id,ty:a.ty,at:a.at,before:a.deployed,target:if a.deployed{None}else{a.deploy_target}};
            if !q.consistent(a)||q.target.is_some_and(|v|!front.contacts.contains(&v.contact)||v.ty!=v.contact.ty)
                ||!q.desired()&&(!front.complete||front.contacts.iter().any(|c|dist(a.at.xy,c.xy)<=12)){continue;}
            let order=Order::InfantryPose{q};
            let Ok(task)=self.l2.assign(TaskSpec{actor:a.id,domain:Domain::Forces,goal:order,claims:vec![],
                deadline:f.now.saturating_add(600),no_progress_limit:600},&f.auth,f.now)else{continue;};
            let revision=self.l2.task(task).map_or(0,|t|t.revision);
            if self.submit_order(Proposal{task,revision,actor:a.id,domain:Domain::Forces,action:order},f,sink)==Submit::Submitted{
                self.recovered.poses.insert(a.id.native,PendingPose{q,task,sent:f.now,detached:false});
                return Report::Submitted;
            }
            self.l2.cancel(task);self.ground_ops.cooldown.insert(a.id,f.now.saturating_add(90));break;
        }
        Report::Waiting
    }
}
