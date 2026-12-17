//! Native walking safety and bounded local escape, adapted from legacy
//! avoidance/unstuck. Host facts certify the whole leg, not merely the post.
//! This is L3 memory bound to the exact L2 task revision, not another task.
use crate::core::{ActorOutput, Fact, Need, Task, TaskId, Tick};
use super::{l0::distance, world::{CellKey,Goal,LocalIntent,Mode,World}};
use std::collections::BTreeSet;

pub const MAX_POSTS:usize=128;
pub const MAX_ESCAPES:u8=2;
pub const STALL:Tick=180;
pub const COOLDOWN:Tick=300;
pub const LEG_WINDOW:Tick=90;
const BOUNCE_LIMIT:u8=6;

#[derive(Clone,Debug)]
pub struct EscapePost {
    pub cell:CellKey,
    pub xy:(i32,i32),
    pub reachable:Fact<bool>,
    pub safe_leg:Fact<bool>,
}
/// Optional current visible threat band from rule-resolved range. Its
/// geometry generates a preference only; native reach and leg safety still
/// determine whether an order is legal.
#[derive(Clone,Copy,Debug)]
pub struct ThreatBand {pub cell:(u16,u16),pub reach:u16,pub extent:(u16,u16)}
/// Legacy avoidance::detour_cell, with bounded arithmetic and map edges.
pub fn corner_leg(from:(i32,i32),goal:(i32,i32),b:ThreatBand,side:i32)->Option<(i32,i32)>{
    if !matches!(side,-1|1)||b.cell.0>=b.extent.0||b.cell.1>=b.extent.1{return None;}
    let dx=i64::from(goal.0)-i64::from(from.0);let dy=i64::from(goal.1)-i64::from(from.1);
    if dx==0&&dy==0{return None;}
    let across_x=dx.abs()>=dy.abs();
    let (uf,ul,tf,tl,sign)=if across_x{
        (i64::from(from.0),i64::from(from.1),i64::from(b.cell.0),i64::from(b.cell.1),dx.signum())
    }else{(i64::from(from.1),i64::from(from.0),i64::from(b.cell.1),i64::from(b.cell.0),dy.signum())};
    let reach=i64::from(b.reach);let margin=reach+1;
    let (f,l)=if (ul-tl).abs()<=reach{(uf,tl+i64::from(side)*margin)}
        else{(tf+sign*margin,ul)};
    let (x,y)=if across_x{(f,l)}else{(l,f)};
    let (x,y)=(u16::try_from(x).ok()?,u16::try_from(y).ok()?);
    (x<b.extent.0&&y<b.extent.1).then_some((i32::from(x),i32::from(y)))
}
fn preferred_side(from:(i32,i32),goal:(i32,i32),b:ThreatBand)->i32{
    let dx=goal.0.abs_diff(from.0);let dy=goal.1.abs_diff(from.1);
    if (dx>=dy&&from.1>i32::from(b.cell.1))||(dx<dy&&from.0>i32::from(b.cell.0)){1}else{-1}
}
#[derive(Clone,Debug)]
pub struct WalkFrame {
    pub observed_at:Tick,
    pub task:TaskId,
    pub revision:u64,
    pub origin:CellKey,
    pub destination:CellKey,
    pub direct_safe:Fact<bool>,
    pub native_stalled:Fact<bool>,
    pub blocker:Option<ThreatBand>,
    pub posts:Vec<EscapePost>,
}
fn current<'a>(w:&'a World,t:&Task<Goal>)->Option<&'a WalkFrame>{
    let Goal::Reach{cell,..}=&t.spec.goal else{return None;};
    let at=w.actors.get(&t.spec.actor)?.position.known()?;
    w.walk_safety.get(&t.spec.actor).filter(|f|f.observed_at==w.tick&&f.task==t.id
        &&f.revision==t.revision&&f.origin==*at&&f.destination==*cell&&f.posts.len()<=MAX_POSTS
        &&f.posts.iter().map(|p|p.cell).collect::<BTreeSet<_>>().len()==f.posts.len())
}
fn valid(p:&EscapePost,at:CellKey,xy:(i32,i32),goal:CellKey)->bool{
    let gap=distance(xy,p.xy);
    p.cell!=at&&p.cell!=goal&&(1..=16).contains(&gap)
        &&p.reachable.known()==Some(&true)&&p.safe_leg.known()==Some(&true)
}
/// L4 validates the exact leg again. Compatibility with old Move-only
/// adapters is handled by the caller only when no walk frame was provided.
pub(crate) fn permits_leg(w:&World,t:&Task<Goal>,to:CellKey)->bool{
    let Some(f)=current(w,t)else{return false;};
    if to==f.destination{return f.direct_safe.known()==Some(&true);}
    let Some(xy)=w.actors.get(&t.spec.actor).and_then(|a|a.xy)else{return false;};
    f.posts.iter().any(|p|p.cell==to&&valid(p,f.origin,xy,f.destination))
}

#[derive(Clone,Debug,Default)]
pub(crate) struct Motion {
    engaged:bool,
    sample:Option<(Tick,(i32,i32))>,
    before:Option<(i32,i32)>,
    best:Option<u64>,
    last_progress:Tick,
    bounce:u8,
    attempts:u8,
    retry_at:Tick,
    active:Option<(CellKey,Tick)>,
    tried:BTreeSet<CellKey>,
}
impl Motion {
    fn observe(&mut self,tick:Tick,xy:(i32,i32),goal:(i32,i32)){
        let d=distance(xy,goal);
        if let Some((old_tick,old))=self.sample{
            if tick<=old_tick{return;}
            if old!=xy{
                self.bounce=if self.before==Some(xy){self.bounce.saturating_add(1)}else{0};
                self.before=Some(old);
            }
        }
        if self.best.is_none_or(|best|d<best){
            self.best=Some(d);self.last_progress=tick;self.bounce=0;
        }
        self.sample=Some((tick,xy));
    }
    pub(crate) fn applies(&self,w:&World,t:&Task<Goal>)->bool{self.engaged||w.walk_safety.contains_key(&t.spec.actor)}
    pub(crate) fn choose(&mut self,w:&World,t:&Task<Goal>)->Option<ActorOutput<LocalIntent>>{
        if !self.applies(w,t){return None;}
        self.engaged=true;
        let blocked=||ActorOutput::Need(Need::RouteSupport);
        if w.graph.is_some()||!w.actors.get(&t.spec.actor).and_then(|a|a.movement.known())
            .is_some_and(|m|m.contains(&Mode::Native)){return Some(blocked());}
        let Some(f)=current(w,t)else{return Some(ActorOutput::Need(Need::Observation));};
        let Goal::Reach{xy:goal,..}=&t.spec.goal else{return Some(blocked());};
        let Some(xy)=w.actors.get(&t.spec.actor).and_then(|a|a.xy)else{return Some(blocked());};
        self.observe(w.tick,xy,*goal);
        let step=|to|ActorOutput::Step(LocalIntent::Travel{to,mode:Mode::Native});
        if let Some((post,until))=self.active{
            if post==f.origin{
                self.active=None;self.last_progress=w.tick;self.bounce=0;
                if f.direct_safe.known()==Some(&true){return Some(step(f.destination));}
            }else if w.tick<until && f.posts.iter().any(|p|p.cell==post&&valid(p,f.origin,xy,f.destination)){
                return Some(step(post));
            }else{self.active=None;}
        }
        let Some(direct)=f.direct_safe.known().copied()else{return Some(ActorOutput::Need(Need::Observation));};
        let stalled=f.native_stalled.known()==Some(&true)||self.bounce>=BOUNCE_LIMIT
            ||w.tick.saturating_sub(self.last_progress)>=STALL;
        if direct&&!stalled{return Some(step(f.destination));}
        if self.attempts>=MAX_ESCAPES||w.tick<self.retry_at{return Some(blocked());}
        // Lateral/backward escape rather than another straight run into the
        // blocker. A later safe forward leg is allowed for an unsafe direct
        // approach. Stable alternating flank priority on repeated escapes.
        let dx=i128::from(goal.0)-i128::from(xy.0);
        let dy=i128::from(goal.1)-i128::from(xy.1);
        let corners=if !direct {f.blocker.map(|b|{
            let side=preferred_side(xy,*goal,b);
            (corner_leg(xy,*goal,b,side),corner_leg(xy,*goal,b,-side))
        })}else{None};
        let best=f.posts.iter().filter(|p|valid(p,f.origin,xy,f.destination)&&!self.tried.contains(&p.cell))
            .filter_map(|p|{
                let sx=i128::from(p.xy.0)-i128::from(xy.0);
                let sy=i128::from(p.xy.1)-i128::from(xy.1);
                let cross=dx*sy-dy*sx;let dot=dx*sx+dy*sy;
                if stalled&&direct&&dot>0&&cross.abs()*3<dot{return None;}
                let flank=if cross==0{2}else if (cross>0)==(self.attempts%2==0){0}else{1};
                let corner=match corners{
                    Some((Some(q),_)) if q==p.xy=>0,
                    Some((_,Some(q))) if q==p.xy=>1,
                    _=>2,
                };
                Some(((corner,flank,distance(p.xy,*goal),distance(xy,p.xy),p.cell),p.cell))
            }).min().map(|(_,cell)|cell);
        let Some(post)=best else{return Some(blocked());};
        self.attempts+=1;self.tried.insert(post);
        self.retry_at=w.tick.saturating_add(COOLDOWN);
        self.active=Some((post,w.tick.saturating_add(LEG_WINDOW)));
        Some(step(post))
    }
}
