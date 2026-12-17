//! Persistent screen duty: individual posts and current local threat evidence.
use crate::core::*;
use super::{world::*,combat::Risk};
use std::collections::{BTreeMap,BTreeSet};
#[derive(Clone,Debug)]
pub struct ScreenPost {
    pub cell:CellKey,pub xy:(i32,i32),pub reachable:Fact<bool>,pub safe:Fact<bool>,
    pub covered:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct ScreenFrame {
    pub observed_at:Tick,
    pub posts:BTreeMap<(ActorId,ActorId),Vec<ScreenPost>>,
}
fn posts(w:&World,a:ActorId,site:ActorId)->Option<&[ScreenPost]>{
    if a==site||a.session!=site.session||!w.authority.permits(a,Domain::Forces){return None;}
    Some(w.screen.as_ref().filter(|f|f.observed_at==w.tick)?.posts.get(&(a,site))?.as_slice())
}
pub fn ready(w:&World,a:ActorId,site:ActorId)->bool{
    let Some(at)=w.actors.get(&a).and_then(|u|u.position.known()) else{return false;};
    posts(w,a,site).is_some_and(|p|p.iter().any(|p|p.cell==*at&&p.safe.known()==Some(&true)
        &&p.covered.known()==Some(&true)))
}
pub fn choose(w:&World,a:ActorId,site:ActorId)->ActorOutput<LocalIntent>{
    choose_scoped(w,a,site,w.micro.contains_key(&a),&BTreeSet::new())
}
pub(crate) fn choose_scoped(w:&World,a:ActorId,site:ActorId,required:bool,excluded:&BTreeSet<ActorId>)->ActorOutput<LocalIntent>{
    let Some(unit)=w.actors.get(&a) else{return ActorOutput::Need(Need::Observation);};
    let Some((at,xy))=unit.position.known().zip(unit.xy) else{return ActorOutput::Need(Need::Observation);};
    let Some(posts)=posts(w,a,site) else{return ActorOutput::Need(Need::Observation);};
    let Some(post)=posts.iter().filter(|p|p.safe.known()==Some(&true) && p.covered.known()==Some(&true)
            && (p.cell==*at || p.reachable.known()==Some(&true)))
        .min_by_key(|p|(p.cell!=*at,super::l0::distance(xy,p.xy),p.cell)) else{return ActorOutput::Need(Need::RouteSupport);};
    if *at!=post.cell{
        if !unit.movement.known().is_some_and(|m|m.contains(&Mode::Native)){return ActorOutput::Need(Need::RouteSupport);}
        return ActorOutput::Step(LocalIntent::Travel{to:post.cell,mode:Mode::Native});
    }
    match super::micro::local(w,a,super::micro::Scope::Screen(site),required,excluded){
        Ok(Some(target))=>ActorOutput::Step(LocalIntent::Engage{target,risk:Risk::Cautious,guard:true}),
        Err(n) if required=>ActorOutput::Need(n),
        _=>ActorOutput::Step(LocalIntent::Standby),
    }
}
pub fn evidence(w:&World,a:ActorId,site:ActorId)->Evidence{
    if ready(w,a,site){Evidence::Maintaining}
    else if posts(w,a,site).is_some(){Evidence::Pending}else{Evidence::Unknown}
}
