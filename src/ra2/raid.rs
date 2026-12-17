//! Explicit current economic-raid advice and verified home withdrawal.
//! From legacy assist/micro.rs mining_raid_objective, safe_mining_raid_leg,
//! emergency_raid_retreat. No remembered enemy identity is a fire target.
use crate::core::{ActorId,Domain,Fact,TaskId,Tick};
use super::{combat::{CombatFrame,TargetPresence},l0::site_risk::{self,Cell,Envelope},
    micro::{self,Category},world::{CellKey,Mode,World}};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_OPERATIONS:usize=32;
pub const MAX_ACTORS:usize=128;
pub const MAX_TARGETS:usize=256;
pub const MAX_PAIRS:usize=8192;
pub const MAX_THREATS:usize=128;
pub const RAID_RADIUS:i32=28;
pub const ASSEMBLY:i32=9;
pub const MIN_HEALTH:u16=700;
#[derive(Clone,Debug)]
pub struct RaidRequest{
    pub target:ActorId,
    pub candidates:BTreeSet<ActorId>,
    pub home:CellKey,
    pub home_xy:Cell,
    pub deadline:Tick,
    pub no_progress_limit:Tick,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct RaidAdvice{
    pub target:ActorId,pub rank:u8,pub members:Vec<ActorId>,pub points:u64,pub enemy_points:u32,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RaidStage{Raiding,Withdrawing}
#[derive(Clone,Debug)]
pub struct RaidOperation{
    pub id:TaskId,pub target:ActorId,pub home:CellKey,pub home_xy:Cell,
    pub stage:RaidStage,pub assignments:BTreeMap<ActorId,TaskId>,
    pub deadline:Tick,pub no_progress_limit:Tick,
}
#[derive(Clone,Debug)]
pub struct RaidThreat{
    pub xy:Cell,
    pub building:bool,
    pub mobile:bool,
    pub operational:Fact<bool>,
    pub dangerous_battery:Fact<bool>,
    /// Current actor-specific rule-resolved fire and control radii.
    pub ground_reach:u16,
    pub control_reach:u16,
}
#[derive(Clone,Debug)]
pub struct RetreatPost{
    pub home:CellKey,pub xy:Cell,
    pub reachable:Fact<bool>,pub safe_leg:Fact<bool>,pub safe_destination:Fact<bool>,
    pub native_move_target:Fact<Option<CellKey>>,
}
#[derive(Clone,Debug)]
pub struct RaidUnit{
    pub origin:CellKey,
    pub eligible:Fact<bool>,
    pub health_permille:Fact<u16>,
    pub points:Fact<u32>,
    /// Current complete legal visible-threat review for this actor.
    pub complete:Fact<bool>,
    pub standing_safe:Fact<bool>,
    pub threats:BTreeMap<ActorId,RaidThreat>,
    /// Already selected L1 home, verified by current native route facts.
    pub retreat:Option<RetreatPost>,
}
#[derive(Clone,Debug)]
pub struct RaidTarget{
    pub category:Fact<Category>,
    pub enslaves:Fact<bool>,
    pub harvester:Fact<bool>,
    pub refinery:Fact<bool>,
    pub base_defense:Fact<bool>,
    pub weapon_records:Fact<u16>,
    pub generates_power:Fact<bool>,
    pub factory:Fact<bool>,
    pub invulnerable:Fact<bool>,
    pub protected_prize:Fact<bool>,
    pub controlled_friend:Fact<bool>,
    pub enemy_points:Fact<u32>,
}
#[derive(Clone,Debug)]
pub struct RaidPair{
    pub origin:CellKey,
    pub target_xy:Cell,
    /// Certified perimeter/firing position rather than the occupied center.
    pub attack_post:Cell,
    pub native_admitted:Fact<bool>,
    pub native_reachable:Fact<bool>,
    pub perimeter:Fact<bool>,
    pub pursuit_safe:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct RaidFrame{
    pub observed_at:Tick,
    pub rebuilding:Fact<bool>,
    pub units:BTreeMap<ActorId,RaidUnit>,
    pub targets:BTreeMap<ActorId,RaidTarget>,
    pub pairs:BTreeMap<(ActorId,ActorId),RaidPair>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Review{Safe,Threat,Unknown}
fn yes(f:&Fact<bool>)->bool{f.known()==Some(&true)}
fn no(f:&Fact<bool>)->bool{f.known()==Some(&false)}
fn cell(xy:(i32,i32))->Option<Cell>{u16::try_from(xy.0).ok().zip(u16::try_from(xy.1).ok())}
fn own_cell(w:&World,a:ActorId)->Option<Cell>{cell(w.actors.get(&a)?.xy?)}
fn target_cell(w:&World,a:ActorId)->Option<Cell>{cell(CombatFrame::current(w)?.hostile_xy(a)?)}
pub fn current(w:&World)->Option<&RaidFrame>{
    w.raid.as_ref().filter(|f|w.graph.is_none()&&f.observed_at==w.tick&&f.units.len()<=MAX_ACTORS
        &&f.targets.len()<=MAX_TARGETS&&f.pairs.len()<=MAX_PAIRS)
}
fn unit<'a>(w:&'a World,a:ActorId)->Option<&'a RaidUnit>{
    let f=current(w)?;
    let u=f.units.get(&a)?;
    let own=w.actors.get(&a)?;
    if !w.authority.permits(a,Domain::Forces)||own.position.known()!=Some(&u.origin)
        ||!own.movement.known().is_some_and(|m|m.contains(&Mode::Native))
        ||!yes(&u.eligible)||u.threats.len()>MAX_THREATS{return None;}
    own_cell(w,a)?;
    Some(u)
}
/// Rank the legacy economic roles by actual native traits. The two forms of
/// slave-based mining are distinct; no type-name list is used.
pub fn target_rank(t:&RaidTarget)->Option<u8>{
    let category=*t.category.known()?;
    let enslaves=*t.enslaves.known()?;
    if enslaves&&category==Category::Building{return Some(0);}
    if enslaves&&category==Category::Vehicle{return Some(1);}
    if yes(&t.harvester){return Some(2);}
    if !no(&t.harvester){return None;}
    if yes(&t.refinery){return Some(3);}
    if !no(&t.refinery)||category!=Category::Building||!no(&t.base_defense)
        ||t.weapon_records.known()!=Some(&0){return None;}
    if yes(&t.generates_power){Some(4)}else if no(&t.generates_power)&&yes(&t.factory){Some(5)}else{None}
}
fn legitimate(t:&RaidTarget)->bool{no(&t.invulnerable)&&no(&t.protected_prize)&&no(&t.controlled_friend)}
pub(crate) fn target_forbidden(w:&World,target:ActorId)->bool{
    CombatFrame::current(w).and_then(|f|f.targets.get(&target))==Some(&TargetPresence::NonHostile)
        ||(target_cell(w,target).is_some()&&current(w).and_then(|f|f.targets.get(&target))
            .is_some_and(|t|yes(&t.invulnerable)||yes(&t.protected_prize)||yes(&t.controlled_friend)))
}
fn envelopes(w:&World,a:ActorId,u:&RaidUnit)->Option<(Vec<Envelope>,Vec<Envelope>)>{
    if !yes(&u.complete){return None;}
    let mut hard=Vec::new();let mut mobile=Vec::new();
    for (&id,p) in &u.threats{
        if id==a||id.session!=a.session||target_cell(w,id)!=Some(p.xy){return None;}
        let operational=*p.operational.known()?;
        let battery=*p.dangerous_battery.known()?;
        if !operational{continue;}
        if p.control_reach>0{hard.push(Envelope{at:p.xy,reach:i32::from(p.control_reach)+2});}
        if p.ground_reach>0{
            let e=Envelope{at:p.xy,reach:i32::from(p.ground_reach)+1};
            if battery||p.building||!p.mobile{hard.push(e);}else{mobile.push(e);}
        }
    }
    Some((hard,mobile))
}
fn leg(w:&World,a:ActorId,u:&RaidUnit,to:Cell,escape:bool)->Review{
    let Some(from)=own_cell(w,a)else{return Review::Unknown;};
    let Some((mut hard,mobile))=envelopes(w,a,u)else{return Review::Unknown;};
    let clear=if escape{
        // Conservative square bound for *all* guns on a withdrawal. Every
        // intersected envelope must be escaped outward, never newly entered.
        hard.extend(mobile);
        site_risk::safe_leg(&hard,from,to,true)&&site_risk::safe_leg(&hard,to,to,false)
    }else{
        site_risk::safe_leg(&hard,from,to,false)
            &&mobile.iter().all(|g|!site_risk::crosses_mobile_range(from,to,g.at,g.reach))
    };
    if clear{Review::Safe}else{Review::Threat}
}
pub fn standing(w:&World,a:ActorId)->Review{
    let Some(u)=unit(w,a)else{return Review::Unknown;};
    if no(&u.standing_safe){return Review::Threat;}
    let Some(at)=own_cell(w,a)else{return Review::Unknown;};
    match leg(w,a,u,at,false){Review::Threat=>Review::Threat,Review::Safe if yes(&u.standing_safe)=>Review::Safe,_=>Review::Unknown}
}
pub fn pursuit(w:&World,a:ActorId,t:ActorId)->Review{
    let state=standing(w,a);if state==Review::Threat{return state;}
    let Some((f,u))=current(w).zip(unit(w,a))else{return Review::Unknown;};
    let Some(target)=f.targets.get(&t)else{return Review::Unknown;};
    let Some(p)=f.pairs.get(&(a,t)).filter(|p|p.origin==u.origin&&target_cell(w,t)==Some(p.target_xy))else{return Review::Unknown;};
    if no(&p.pursuit_safe){return Review::Threat;}
    let route=leg(w,a,u,p.attack_post,false);
    if route==Review::Threat{return Review::Threat;}
    if state!=Review::Safe||!legitimate(target)||target_rank(target).is_none()
        ||!yes(&p.native_admitted)||!yes(&p.native_reachable)||!yes(&p.pursuit_safe)
        ||(target.category.known()==Some(&Category::Building)&&!yes(&p.perimeter))
        ||micro::permits_attack(w,a,t,false,false).is_err()
        ||route!=Review::Safe{return Review::Unknown;}
    Review::Safe
}
pub fn retreat_admitted(w:&World,a:ActorId,home:CellKey,xy:Cell)->bool{
    let Some(u)=unit(w,a)else{return false;};
    u.retreat.as_ref().is_some_and(|r|r.home==home&&r.xy==xy
        &&yes(&r.reachable)&&yes(&r.safe_leg)&&yes(&r.safe_destination)
        &&leg(w,a,u,xy,true)==Review::Safe)
}
pub(crate) fn retreat_native_lost(w:&World,a:ActorId,home:CellKey)->bool{
    unit(w,a).and_then(|u|u.retreat.as_ref()).is_some_and(|r|r.home==home
        &&r.native_move_target.known().is_some_and(|d|*d!=Some(home)))
}
pub fn weak(w:&World,a:ActorId)->bool{
    unit(w,a).and_then(|u|u.health_permille.known()).is_some_and(|&hp|hp<MIN_HEALTH)
}
pub fn known_overmatched(w:&World,target:ActorId,live:&BTreeSet<ActorId>)->bool{
    let Some(enemy)=current(w).and_then(|f|f.targets.get(&target)).and_then(|t|t.enemy_points.known())else{return false;};
    // Even the total healthy projected members cannot finance this fight.
    let Some(points)=live.iter().try_fold(0u64,|sum,&a|{
        Some(sum.saturating_add(u64::from(*unit(w,a)?.points.known()?)))
    })else{return false;};
    u64::from(*enemy)>points.saturating_mul(2)/3
}
fn local_cohort(w:&World,target:ActorId,pop:&BTreeSet<ActorId>,home:CellKey,home_xy:Cell,require_home:bool)->Option<RaidAdvice>{
    if pop.len()>MAX_ACTORS{return None;}
    let f=current(w)?;
    if !no(&f.rebuilding){return None;}
    let ty=f.targets.get(&target)?;
    let rank=target_rank(ty)?;
    let enemy=*ty.enemy_points.known()?;
    let at=target_cell(w,target)?;
    let eligible:Vec<_>=pop.iter().filter_map(|&a|{
        let u=unit(w,a)?;let xy=own_cell(w,a)?;
        if a==target||a.session!=target.session||!u.health_permille.known().is_some_and(|hp|(MIN_HEALTH..=1000).contains(hp))
            ||site_risk::cell_distance(at,xy)>RAID_RADIUS||pursuit(w,a,target)!=Review::Safe
            ||(require_home&&!retreat_admitted(w,a,home,home_xy)){return None;}
        let points=*u.points.known()?;if points==0{return None;}
        Some((a,xy,points))
    }).collect();
    // One actual local 9-cell cohort, not disconnected pairs whose points
    // would be aggregated from different sides of the target.
    let mut best:Option<(u64,Vec<ActorId>)>=None;
    for &(_,anchor,_) in &eligible{
        let members:Vec<_>=eligible.iter().filter(|(_,xy,_)|site_risk::cell_distance(*xy,anchor)<=ASSEMBLY).collect();
        if members.len()<2{continue;}
        let points=members.iter().fold(0u64,|sum,p|sum.saturating_add(u64::from(p.2)));
        if u64::from(enemy)>points.saturating_mul(2)/3{continue;}
        let ids:Vec<_>=members.iter().map(|p|p.0).collect();
        if best.as_ref().is_none_or(|(old,old_ids)|points>*old||(points==*old&&ids.as_slice()<old_ids.as_slice())){best=Some((points,ids));}
    }
    let (points,members)=best?;
    Some(RaidAdvice{target,rank,members,points,enemy_points:enemy})
}
pub fn review(w:&World,r:&RaidRequest)->Option<RaidAdvice>{
    local_cohort(w,r.target,&r.candidates,r.home,r.home_xy,true)
}
pub(crate) fn continuing(w:&World,target:ActorId,live:&BTreeSet<ActorId>,home:CellKey,xy:Cell)->Option<RaidAdvice>{
    local_cohort(w,target,live,home,xy,false)
}
/// Discovery advice only, with current visible identities and deterministic
/// economic preference. L1 must name the actual target and home for launch.
pub fn ranked(w:&World,pop:&BTreeSet<ActorId>,home:CellKey,xy:Cell)->Vec<RaidAdvice>{
    let Some(f)=current(w)else{return Vec::new();};
    if pop.len()>MAX_ACTORS{return Vec::new();}
    let mut advice:Vec<_>=f.targets.keys().filter_map(|&t|local_cohort(w,t,pop,home,xy,true)).collect();
    advice.sort_by_key(|a|{
        let distance=target_cell(w,a.target).map_or(u64::MAX,|p|a.members.iter()
            .map(|&id|own_cell(w,id).map_or(u64::MAX,|q|site_risk::cell_distance(p,q) as u64))
            .fold(0u64,u64::saturating_add)/(a.members.len().max(1) as u64));
        (a.rank,distance,a.target)
    });
    advice
}
