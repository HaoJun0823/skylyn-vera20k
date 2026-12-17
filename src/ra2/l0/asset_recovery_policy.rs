//! Remote yard salvage selection from legacy assist/asset_recovery.rs.
//! Native conversion identity and execution remain in ra2/recovery.rs and
//! Controller. A nearby newly seen maker is never an effect receipt.
use crate::core::{ActorId, Fact, Tick};
use crate::ra2::{recovery, world::{CellKey, World}};
use super::site_risk::{Cell, cell_distance};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_YARDS: usize = 512;
pub const MAX_ROUTES: usize = 8192;
#[derive(Clone, Debug)]
pub struct Yard {
    pub yard: Fact<bool>,
    pub orderable: Fact<bool>,
    pub captured: Fact<bool>,
    pub foreign: Fact<bool>,
    pub health_permille: Fact<u16>,
    pub visible_attackers: Fact<usize>,
    pub other_home_near: Fact<bool>,
}
#[derive(Clone, Debug)]
pub struct Exit {
    pub key: CellKey,
    pub cell: Cell,
    /// Actual native maker type can deploy into a yard.
    pub maker_supported: Fact<bool>,
    /// Current prospective origin and at least one perimeter route.
    pub origin_safe: Fact<bool>,
    pub perimeter_safe_reachable: Fact<bool>,
    pub ground_playable: Fact<bool>,
    /// Native route cost is optional for selection; use geometry as legacy.
    pub origin: Cell,
}
#[derive(Clone, Debug)]
pub struct YardRecoveryFrame {
    pub observed_at: Tick,
    /// Complete projection of actually owned yards, not inferred lost yards.
    pub complete_yards: Fact<bool>,
    pub yards: BTreeMap<ActorId,Yard>,
    pub exits: BTreeMap<(ActorId,ActorId),Vec<Exit>>,
    /// Actual current successor-to-post witness, not a pre-pack estimate.
    pub return_routes: BTreeMap<(ActorId,ActorId,CellKey),Fact<bool>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryAdvice {
    pub source: ActorId,
    pub anchor: ActorId,
    pub post: CellKey,
    pub xy: Cell,
    pub emergency: bool,
}
fn yes(f:&Fact<bool>)->bool { f.known()==Some(&true) }
fn cell(w:&World,id:ActorId)->Option<Cell> {
    let unit=w.actors.get(&id)?;
    unit.position.known()?;
    let (x,y)=unit.xy?;
    u16::try_from(x).ok().zip(u16::try_from(y).ok())
}
fn current(w:&World)->Option<&YardRecoveryFrame> {
    w.yard_recovery.as_ref().filter(|f| f.observed_at==w.tick && yes(&f.complete_yards)
        && f.yards.len()<=MAX_YARDS && f.exits.len()<=MAX_ROUTES && f.return_routes.len()<=MAX_ROUTES
        && f.exits.values().try_fold(0usize,|n,v|n.checked_add(v.len())).is_some_and(|n|n<=MAX_ROUTES))
}
fn live_yard(w:&World,id:ActorId,y:&Yard)->bool {
    recovery::owned(w,id) && yes(&y.yard) && yes(&y.orderable)
        && y.health_permille.known().is_some_and(|hp| (1..=1000).contains(hp)) && cell(w,id).is_some()
}
pub fn emergency_pack(health:u16,attackers:usize)->bool {
    (health<=750 && attackers>=2) || (health<=400 && attackers>=1)
}
fn rear_post_of(home:Cell,post:Cell)->bool {
    let (x,y)=(home.0.abs_diff(post.0),home.1.abs_diff(post.1));
    matches!((x,y),(3,0)|(0,3)|(4,4)|(6,0)|(0,6)|(6,6))
}
fn safe_exit(home:Cell,e:&Exit)->bool {
    rear_post_of(home,e.cell) && yes(&e.maker_supported) && yes(&e.origin_safe)
        && yes(&e.perimeter_safe_reachable) && yes(&e.ground_playable)
}
/// L2 passes only surviving anchors it has not committed to conversion.
/// The selected anchor must be currently owned, healthy, and distinct.
pub fn advise(w:&World, source:ActorId, preferred:Option<ActorId>,
    available_anchors:&BTreeSet<ActorId>) -> Option<RecoveryAdvice> {
    let f=current(w)?;
    let yard=f.yards.get(&source)?;
    if !live_yard(w,source,yard) || !recovery::packable(w,source) { return None; }
    let origin=cell(w,source)?;
    let anchor=f.yards.iter().filter(|entry| {
        let (id,y)=(*entry.0,entry.1);
        id!=source && id.session==source.session && available_anchors.contains(&id)
            && live_yard(w,id,y) && y.captured.known().is_some()
    }).min_by_key(|entry| {
        let (id,y)=(*entry.0,entry.1);
        (preferred!=Some(id), *y.captured.known().unwrap_or(&true),id)
    }).map(|(&id,_)|id)?;
    let home=cell(w,anchor)?;
    if cell_distance(home,origin)<=14 { return None; }
    let captured=*yard.captured.known()?;
    let emergency=yard.health_permille.known().zip(yard.visible_attackers.known())
        .is_some_and(|(&hp,&n)|emergency_pack(hp,n))
        && yard.other_home_near.known()==Some(&false);
    if !captured && !emergency { return None; }
    let exit=f.exits.get(&(source,anchor))?.iter().filter(|e|safe_exit(home,e))
        .min_by_key(|e|(cell_distance(e.origin,e.cell),e.cell,e.key))?;
    Some(RecoveryAdvice{source,anchor,post:exit.key,xy:exit.cell,emergency})
}
/// Refresh exactly the pinned source, anchor and native key. Selecting a
/// different valid exit does not silently change the already accepted goal.
pub fn pack_review(w:&World,a:&RecoveryAdvice,available:&BTreeSet<ActorId>)->bool {
    let Some(f)=current(w) else{return false;};
    let Some(yard)=f.yards.get(&a.source) else{return false;};
    let Some(anchor)=f.yards.get(&a.anchor) else{return false;};
    let Some(home)=cell(w,a.anchor) else{return false;};
    let Some(origin)=cell(w,a.source) else{return false;};
    let remote=cell_distance(home,origin)>14;
    let emergency=yard.health_permille.known().zip(yard.visible_attackers.known())
        .is_some_and(|(&hp,&n)|emergency_pack(hp,n)) && yard.other_home_near.known()==Some(&false);
    a.source!=a.anchor && a.source.session==a.anchor.session && available.contains(&a.anchor)
        && live_yard(w,a.source,yard) && recovery::packable(w,a.source)
        && live_yard(w,a.anchor,anchor) && remote && (yes(&yard.captured)||emergency)
        && f.exits.get(&(a.source,a.anchor)).is_some_and(|routes|routes.iter()
            .any(|e| e.key==a.post && e.cell==a.xy && safe_exit(home,e)))
}
pub fn return_review(w:&World,a:&RecoveryAdvice,maker:ActorId,available:&BTreeSet<ActorId>)->bool {
    let Some(f)=current(w) else{return false;};
    let Some(anchor)=f.yards.get(&a.anchor) else{return false;};
    let Some(home)=cell(w,a.anchor) else{return false;};
    maker!=a.source && maker!=a.anchor && maker.session==a.source.session
        && available.contains(&a.anchor) && live_yard(w,a.anchor,anchor)
        && recovery::owned(w,maker) && cell(w,maker).is_some() && rear_post_of(home,a.xy)
        && f.return_routes.get(&(maker,a.anchor,a.post)).is_some_and(yes)
}

/// L1 can compare verified salvage opportunities without giving L0 authority
/// to choose or pack any yard. Legacy urgency/foreign/distance ordering.
pub fn ranked_recoveries(w:&World, available:&BTreeSet<ActorId>)->Vec<RecoveryAdvice> {
    let Some(f)=current(w) else{return Vec::new();};
    let mut result:Vec<_>=f.yards.iter().filter_map(|(&source,y)|{
        let foreign=*y.foreign.known()?;
        let advice=advise(w,source,None,available)?;
        let distance=cell_distance(cell(w,source)?,cell(w,advice.anchor)?);
        Some(((!advice.emergency,!foreign,distance,source),advice))
    }).collect();
    result.sort_by_key(|(key,_)|*key);
    result.into_iter().map(|(_,advice)|advice).collect()
}
