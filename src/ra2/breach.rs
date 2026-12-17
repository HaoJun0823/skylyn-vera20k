//! Wall overlays are force-fire targets, not movement destinations.
use crate::core::*;
use super::world::*;
use std::collections::BTreeMap;
#[derive(Clone,Debug)]
pub struct FiringPost {
    pub cell:CellKey,pub xy:(u16,u16),pub reachable:Fact<bool>,pub safe:Fact<bool>,
    pub minimum_range:i32,pub range:i32,
}
#[derive(Clone,Debug)]
pub struct WallAccess {
    pub wall_xy:(u16,u16),pub hostile_wall:Fact<bool>,pub compatible_weapon:Fact<bool>,
    pub posts:Vec<FiringPost>,
}
#[derive(Clone,Debug)]
pub struct BreachFrame {
    pub observed_at:Tick,
    pub access:BTreeMap<(ActorId,ActorId,CellKey),WallAccess>,
    pub entrance_open:BTreeMap<ActorId,Fact<bool>>,
}
/// Port of legacy capture_access::within_wall_weapon_annulus.
/// RA2 uses 256 leptons per cell; widened arithmetic avoids overflow.
pub fn within_annulus(post:(u16,u16),wall:(u16,u16),minimum:i32,range:i32)->bool{
    if range<=0{return false;}
    let dx=i128::from(post.0)-i128::from(wall.0);
    let dy=i128::from(post.1)-i128::from(wall.1);
    let d=(dx*dx+dy*dy)*256*256;
    let inner=i128::from(minimum.max(0));let outer=i128::from(range);
    d>inner*inner&&d<=outer*outer
}
fn frame(w:&World)->Option<&BreachFrame>{w.breach.as_ref().filter(|f|f.observed_at==w.tick)}
pub fn evidence(w:&World,target:ActorId)->Evidence{
    match frame(w).and_then(|f|f.entrance_open.get(&target)).and_then(Fact::known){
        Some(true)=>Evidence::Satisfied,Some(false)=>Evidence::Pending,None=>Evidence::Unknown,
    }
}
pub fn choose(w:&World,a:ActorId,target:ActorId)->ActorOutput<LocalIntent>{
    if !w.authority.permits(a,Domain::Forces)||a.session!=target.session||evidence(w,target)!=Evidence::Pending{
        return ActorOutput::Need(Need::Observation);
    }
    let Some(unit)=w.actors.get(&a) else{return ActorOutput::Need(Need::Observation);};
    let Some((xy,at))=unit.xy.zip(unit.position.known()) else{return ActorOutput::Need(Need::Observation);};
    let mut best=None;
    for (&(actor,site,wall),access) in &frame(w).unwrap().access{
        if actor!=a||site!=target||access.hostile_wall.known()!=Some(&true)||access.compatible_weapon.known()!=Some(&true){continue;}
        for post in &access.posts{
            if post.cell==wall||post.reachable.known()!=Some(&true)||post.safe.known()!=Some(&true)
                ||(*at==post.cell&&xy!=(i32::from(post.xy.0),i32::from(post.xy.1)))
                ||(*at!=post.cell&&!unit.movement.known().is_some_and(|m|m.contains(&Mode::Native)))
                ||!within_annulus(post.xy,access.wall_xy,post.minimum_range,post.range){continue;}
            let score=(super::l0::distance(xy,(i32::from(post.xy.0),i32::from(post.xy.1))),wall,post.cell);
            if best.is_none_or(|b|score<b){best=Some(score);}
        }
    }
    match best{
        Some((_,wall,post)) if *at==post=>ActorOutput::Step(LocalIntent::Breach{wall}),
        Some((_,_,post))=>ActorOutput::Step(LocalIntent::Travel{to:post,mode:Mode::Native}),
        None=>ActorOutput::Need(Need::RouteSupport),
    }
}
