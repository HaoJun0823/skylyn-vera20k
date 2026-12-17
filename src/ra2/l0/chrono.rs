//! Relative landing geometry and scoring from legacy super_ops.rs.
use crate::core::{ActorId,Fact,Domain,Tick};
use crate::ra2::world::{World,CellKey};
use std::collections::{BTreeMap,BTreeSet};
pub type Cell=(u16,u16);
fn translated(cell:Cell,dx:i32,dy:i32)->Option<Cell>{
    Some((u16::try_from(i32::from(cell.0)+dx).ok()?,
        u16::try_from(i32::from(cell.1)+dy).ok()?))
}
pub fn landing_offset(source:Cell,dest:Cell,actor:Cell)->Option<Cell>{
    translated(dest,i32::from(actor.0)-i32::from(source.0),
        i32::from(actor.1)-i32::from(source.1))
}
pub fn rear_landing(home:Cell,target:Cell,landing:Cell)->bool{
    let dx=i64::from(target.0)-i64::from(home.0);
    let dy=i64::from(target.1)-i64::from(home.1);
    let lx=i64::from(landing.0)-i64::from(target.0);
    let ly=i64::from(landing.1)-i64::from(target.1);
    dx*lx+dy*ly>0
}
#[derive(Clone,Debug)]
pub struct Landing {
    pub origin:Cell,
    pub landing:Cell,
    pub native_origin:CellKey,
    pub native_landing:CellKey,
    pub compatible:Fact<bool>,
    pub safe:Fact<bool>,
    pub unoccupied:Fact<bool>,
    pub approach:Fact<bool>,
    pub saved:Fact<i32>,
    pub points:Fact<i32>,
}
#[derive(Clone,Debug)]
pub struct ChronoSurvey {
    pub observed_at:Tick,
    pub source:Cell,
    pub destination:Cell,
    pub target:ActorId,
    pub target_cell:Cell,
    pub home:Option<Cell>,
    pub source_admitted:Fact<bool>,
    pub destination_admitted:Fact<bool>,
    pub target_eligible:Fact<bool>,
    pub complete:Fact<bool>,
    pub members:BTreeMap<ActorId,Landing>,
}
/// All members must individually satisfy the landing contract.
/// A bad member invalidates this formation, not just its score.
pub fn score(w:&World,s:&ChronoSurvey)->Option<i64>{
    if s.observed_at!=w.tick||s.members.len()<2
        ||[&s.source_admitted,&s.destination_admitted,&s.target_eligible,&s.complete]
            .iter().any(|f|f.known()!=Some(&true)){return None;}
    let mut occupied=BTreeSet::new();
    let mut native=BTreeSet::new();
    let mut points=0i64;
    let mut saved=0i64;
    for (&id,m) in &s.members{
        if id==s.target||id.session!=s.target.session||!w.authority.permits(id,Domain::Forces)
            ||w.actors.get(&id)?.position.known()!=Some(&m.native_origin)
            ||landing_offset(s.source,s.destination,m.origin)!=Some(m.landing)
            ||!occupied.insert(m.landing)||!native.insert(m.native_landing)
            ||[&m.compatible,&m.safe,&m.unoccupied,&m.approach].iter().any(|f|f.known()!=Some(&true)){
            return None;
        }
        let b=*m.saved.known()?;
        let p=*m.points.known()?;
        if b<=0||p<=0{return None;}
        saved=saved.saturating_add(i64::from(b));
        points=points.saturating_add(i64::from(p));
    }
    if saved<(s.members.len() as i64).saturating_mul(12){return None;}
    let value=points.saturating_mul(saved);
    Some(if s.home.is_some_and(|h|rear_landing(h,s.target_cell,s.destination)){
        value.saturating_add(value/5)
    }else{value})
}
pub fn choose<'a>(w:&World,plans:&'a [ChronoSurvey])->Option<&'a ChronoSurvey>{
    plans.iter().filter_map(|p|Some((score(w,p)?,p))).max_by_key(|(v,p)|
        (*v,p.members.len(),std::cmp::Reverse(p.source),std::cmp::Reverse(p.destination),
         std::cmp::Reverse(p.target))).map(|(_,p)|p)
}
