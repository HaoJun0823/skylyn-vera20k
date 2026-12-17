//! Area evaluation adapted from legacy assist/super_ops.rs.
use crate::core::{Fact,Tick,ActorId};
use crate::ra2::world::CellKey;
use std::collections::{BTreeMap,BTreeSet};
pub type Cell=(u16,u16);
pub type Offset=(i32,i32);
fn rectangle(width:i32,height:i32)->Vec<Offset> {
    (-height/2..-height/2+height).flat_map(|dy|
        (-width/2..-width/2+width).map(move |dx|(dx,dy))).collect()
}

fn translated(cell:Cell,dx:i32,dy:i32)->Option<Cell>{
    Some((u16::try_from(i32::from(cell.0)+dx).ok()?,
        u16::try_from(i32::from(cell.1)+dy).ok()?))
}

#[derive(Debug,Clone,Copy,Default)]
struct Score {value:i64,count:usize,risk:i64,forbidden:bool}
impl Score {fn net(self)->i64{self.value.saturating_sub(self.risk)}}
fn add_coverage(scores:&mut BTreeMap<Cell,Score>,cell:Cell,offsets:&[Offset],value:i64) {
    if value<=0{return;}
    for &(dx,dy) in offsets {
        if let Some(center)=translated(cell,-dx,-dy) {
            let s=scores.entry(center).or_default();
            s.value=s.value.saturating_add(value);
            s.count+=1;
        }
    }
}

fn add_risk(scores:&mut BTreeMap<Cell,Score>,cell:Cell,offsets:&[Offset],
    risk:i64,forbidden:bool)
{
    for &(dx,dy) in offsets {
        if let Some(s)=translated(cell,-dx,-dy).and_then(|p|scores.get_mut(&p)) {
            s.risk=s.risk.saturating_add(risk.max(0));
            s.forbidden|=forbidden;
        }
    }
}

fn ranked(scores:BTreeMap<Cell,Score>)->Vec<(Cell,Score)> {
    let mut rows:Vec<_>=scores.into_iter().filter(|(_,s)|!s.forbidden&&s.net()>0).collect();
    rows.sort_unstable_by_key(|(cell,s)|(std::cmp::Reverse(s.net()),
        std::cmp::Reverse(s.count),*cell));
    rows
}
/// No silent clipping of oversized or unmodeled effect geometry.
pub fn rectangular_footprint(width:i32,height:i32)->Option<Vec<Offset>>{
    (1..=32).contains(&width).then_some(())?;
    (1..=32).contains(&height).then_some(())?;
    Some(rectangle(width,height))
}
#[derive(Clone,Debug)]
pub struct AreaEffect {
    pub actor:ActorId,
    pub cell:Cell,
    pub benefit:Fact<i64>,
    pub risk:Fact<i64>,
    pub forbidden:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct AreaSurvey {
    pub observed_at:Tick,
    /// Exact interpreted offsets for this effect; not a default stock shape.
    pub offsets:Vec<Offset>,
    pub effects:Vec<AreaEffect>,
    /// Host-proven visible, legal native target centers.
    pub admitted:BTreeMap<Cell,CellKey>,
    /// Positive evidence that all relevant collateral receivers were surveyed.
    pub complete:Fact<bool>,
}
pub fn candidates(now:Tick,s:&AreaSurvey,min_net:i64)->Vec<(CellKey,i64)>{
    if now!=s.observed_at||s.complete.known()!=Some(&true)||min_net<0
        ||s.offsets.is_empty()||s.offsets.len()>4225
        ||s.offsets.iter().any(|&(x,y)|!(-32..=32).contains(&x)||!(-32..=32).contains(&y)){
        return vec![];
    }
    let offsets:Vec<_>=s.offsets.iter().copied().collect::<BTreeSet<_>>().into_iter().collect();
    let mut scores=BTreeMap::new();
    let mut seen=BTreeSet::new();
    for e in &s.effects{
        if !seen.insert(e.actor){return vec![];}
        let (Some(&b),Some(&r),Some(_))=(e.benefit.known(),e.risk.known(),e.forbidden.known()) else{return vec![];};
        if b<0||r<0{return vec![];}
        add_coverage(&mut scores,e.cell,&offsets,b);
    }
    for e in &s.effects{
        add_risk(&mut scores,e.cell,&offsets,*e.risk.known().unwrap(),*e.forbidden.known().unwrap());
    }
    ranked(scores).into_iter().filter_map(|(c,v)|
        (v.net()>=min_net).then(||s.admitted.get(&c).map(|&key|(key,v.net()))).flatten()).collect()
}
