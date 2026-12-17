//! Typed area evaluation from legacy assist/super_ops.rs. Native RuleSet,
//! receiver masks and legal Observation supply geometry and estimates.
//! This module estimates benefit/risk, never applies effects or writes orders.
use crate::core::{ActorId,Domain,Fact,Tick};
use super::{ability::AbilityId,combat::CombatFrame,micro::Category,world::{World,CellKey}};
use super::l0::super_area::{Cell,Offset};
use std::collections::{BTreeMap,BTreeSet};
pub const MAX_OFFERS:usize=64;
pub const MAX_ROWS:usize=1024;
pub const MAX_CENTERS:usize=4096;
pub const MAX_OFFSETS:usize=4489;
pub const MAX_FOUNDATION:usize=64;
pub const MAX_WORK:usize=2_000_000;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum AreaKind{Dominator,Curtain,Mutation}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Relation{Own,Hostile,Allied,Neutral}
#[derive(Clone,Debug)]
pub struct AreaRow{
    pub actor:ActorId,pub cell:Cell,
    /// Actual current building footprint, including anchor; units have one cell.
    pub foundation:Vec<Cell>,
    pub relation:Fact<Relation>,pub category:Fact<Category>,
    pub cost:Fact<i32>,pub hp:Fact<i32>,pub strength:Fact<i32>,
    pub ground:Fact<bool>,pub invulnerable:Fact<bool>,pub immune:Fact<bool>,
    pub affected:Fact<bool>,pub capture_eligible:Fact<bool>,pub mutation_eligible:Fact<bool>,
    pub organic:Fact<bool>,pub manual:Fact<bool>,pub combat:Fact<bool>,
    pub critical:Fact<bool>,pub protected_prize:Fact<bool>,
    /// Base defence, power, or actual production capability.
    pub strategic_building:Fact<bool>,
    /// Native conventional own vehicle, with current service and warp
    /// eligibility checked by the host; Forces grant is checked here.
    pub protectable:Fact<bool>,
    pub incoming:Fact<u64>,pub threat_output:Fact<u64>,pub engaged:Fact<bool>,pub points:Fact<u32>,
    /// Per-center modeled native damage to this actor, before capture.
    /// Missing estimate cannot be promoted to a good capture or strike.
    pub damage:BTreeMap<Cell,Fact<i32>>,
}
#[derive(Clone,Debug)]
pub struct AreaOffer{
    pub kind:AreaKind,pub ready:Fact<bool>,pub complete:Fact<bool>,
    pub rule_supported:Fact<bool>,
    /// Exact native capture/protection/mutation effect offsets.
    pub offsets:Vec<Offset>,
    /// Conservative native damage footprint for Dominator; empty only
    /// when native damage is known disabled.
    pub blast_offsets:Vec<Offset>,pub damage_enabled:Fact<bool>,
    pub no_power_outage:Fact<bool>,pub native_nonexplosive_mutation:Fact<bool>,
    pub rows:Vec<AreaRow>,pub admitted:BTreeMap<Cell,CellKey>,
}
#[derive(Clone,Debug)]
pub struct AreaFrame{
    pub observed_at:Tick,pub offers:BTreeMap<(ActorId,AbilityId),AreaOffer>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Advice{pub cell:Cell,pub key:CellKey,pub net:i64,pub covered:usize}
fn yes(f:&Fact<bool>)->bool{f.known()==Some(&true)}
fn no(f:&Fact<bool>)->bool{f.known()==Some(&false)}
fn offsets(v:&[Offset])->Option<BTreeSet<Offset>>{
    if v.is_empty()||v.len()>MAX_OFFSETS||v.iter().any(|&(x,y)|!(-33..=33).contains(&x)||!(-33..=33).contains(&y)){return None;}
    Some(v.iter().copied().collect())
}
fn includes(center:Cell,at:Cell,offset:&BTreeSet<Offset>)->bool{
    offset.contains(&(i32::from(at.0)-i32::from(center.0),i32::from(at.1)-i32::from(center.1)))
}
pub fn current(w:&World,source:ActorId,ability:AbilityId)->Option<&AreaOffer>{
    let f=w.super_area.as_ref().filter(|f|f.observed_at==w.tick&&f.offers.len()<=MAX_OFFERS)?;
    f.offers.get(&(source,ability))
}
pub fn value(cost:i32,hp:i32,strength:i32)->Option<i64>{
    if cost<0||hp<=0||strength<=0{return None;}
    let hp=i64::from(hp.min(strength));
    Some(i64::from(cost.max(100))*(50+50*hp/i64::from(strength))/100)
}
/// All actor rows are current, legal relevant receivers. No hidden actors
/// may be supplied; exact hostile identity and location intersect CombatFrame.
fn validate(w:&World,source:ActorId,o:&AreaOffer)->Option<()>{
    if !w.authority.permits(source,Domain::Abilities)||!yes(&o.ready)||!yes(&o.complete)||!yes(&o.rule_supported)
        ||o.rows.len()>MAX_ROWS||o.admitted.len()>MAX_CENTERS{return None;}
    let work=o.rows.iter().try_fold(0usize,|sum,r|sum.checked_add(r.foundation.len().max(1)))?;
    if work.saturating_mul(o.admitted.len())>MAX_WORK{return None;}
    let mut seen=BTreeSet::new();let mut keys=BTreeSet::new();
    if !o.admitted.values().all(|&k|keys.insert(k)){return None;}
    for r in &o.rows{
        let relation=*r.relation.known()?;
        let category=*r.category.known()?;
        value(*r.cost.known()?,*r.hp.known()?,*r.strength.known()?)?;
        if r.actor.session!=source.session||!seen.insert(r.actor)||r.foundation.is_empty()
            ||r.foundation.len()>MAX_FOUNDATION||!r.foundation.contains(&r.cell)
            ||r.foundation.iter().copied().collect::<BTreeSet<_>>().len()!=r.foundation.len()
            ||category!=Category::Building&&r.foundation.as_slice()!=[r.cell]
            ||r.damage.len()>MAX_CENTERS
            ||[&r.ground,&r.invulnerable,&r.immune,&r.affected,&r.protected_prize].iter().any(|v|v.known().is_none()){
            return None;
        }
        if relation==Relation::Hostile&&CombatFrame::current(w).and_then(|f|f.hostile_xy(r.actor))
            !=Some((i32::from(r.cell.0),i32::from(r.cell.1))){return None;}
        if let Some(u)=w.actors.get(&r.actor){
            if relation!=Relation::Own||u.position.known().is_none()||u.xy!=Some((i32::from(r.cell.0),i32::from(r.cell.1))){return None;}
        }
    }
    Some(())
}
/// Rank only native-admitted visible centers. Benefit is counted once per
/// actor even if several foundation cells intersect. Capture and blast are
/// separate geometries. For an explicit prepared Curtain group, positive
/// protectable members may contribute intended combat value before firing.
pub fn ranked(w:&World,source:ActorId,ability:AbilityId,kind:AreaKind,
    excluded:&BTreeSet<ActorId>,prepared:&BTreeSet<ActorId>,min_net:i64)->Vec<Advice>{
    let Some(o)=current(w,source,ability).filter(|o|o.kind==kind)else{return vec![];};
    if min_net<0||validate(w,source,o).is_none(){return vec![];}
    let Some(effect)=offsets(&o.offsets)else{return vec![];};
    let blast=match kind{
        AreaKind::Dominator if yes(&o.damage_enabled)=>{let Some(v)=offsets(&o.blast_offsets)else{return vec![];};v},
        AreaKind::Dominator if no(&o.damage_enabled)&&o.blast_offsets.is_empty()=>BTreeSet::new(),
        AreaKind::Curtain if yes(&o.no_power_outage)=>BTreeSet::new(),
        AreaKind::Mutation if yes(&o.native_nonexplosive_mutation)=>BTreeSet::new(),
        _=>return vec![],
    };
    let mut out=Vec::new();
    'center: for (&at,&key) in &o.admitted{
        let mut benefit=0i64;let mut risk=0i64;let mut count=0usize;
        for r in &o.rows{
            let rel=*r.relation.known().unwrap();
            let category=*r.category.known().unwrap();
            let hp=*r.hp.known().unwrap();
            let price=value(*r.cost.known().unwrap(),hp,*r.strength.known().unwrap()).unwrap();
            let prize=excluded.contains(&r.actor)||yes(&r.protected_prize);
            let hit=r.foundation.iter().any(|&p|includes(at,p,&effect));
            let damaged=r.foundation.iter().any(|&p|includes(at,p,&blast));
            if !hit&&!damaged{continue;}
            let mut gain=0i64;
            match kind{
                AreaKind::Dominator=>{
                    if hit&&yes(&r.ground)&&yes(&r.affected){
                        if r.capture_eligible.known().is_none(){continue 'center;}
                        if yes(&r.capture_eligible){
                            if prize||matches!(rel,Relation::Allied|Relation::Neutral){continue 'center;}
                            if rel==Relation::Hostile&&!yes(&r.invulnerable)&&!yes(&r.immune){
                                let fatal=if damaged{
                                    let Some(&d)=r.damage.get(&at).and_then(Fact::known)else{continue 'center;};
                                    if d<0{continue 'center;}d>=hp
                                }else{false};
                                let Some(&fight)=r.combat.known()else{continue 'center;};
                                gain=price.saturating_mul(if fatal{1}else if fight{5}else{2});
                            }
                        }
                    }
                    if damaged&&!yes(&r.invulnerable){
                        if prize{continue 'center;}
                        if rel!=Relation::Hostile{
                            // Blast is conservatively a threat across the
                            // full receiver foundations, not guaranteed damage.
                            if rel!=Relation::Own||category==Category::Building||!no(&r.critical){continue 'center;}
                            risk=risk.saturating_add(price.saturating_mul(3));
                        }else if category==Category::Building&&!yes(&r.immune){
                            let (Some(&d),Some(&strategic))=(r.damage.get(&at).and_then(Fact::known),r.strategic_building.known())else{continue 'center;};
                            if d<0{continue 'center;}
                            if d>0{let v=price.saturating_mul(if strategic{2}else{1}).saturating_mul(i64::from(d.min(hp)))/i64::from(hp);
                                gain=gain.max(if r.foundation.contains(&at){v}else{v/5});}
                        }
                    }
                }
                AreaKind::Curtain=>{
                    if !hit||!yes(&r.ground)||!yes(&r.affected){continue;}
                    if prize||rel!=Relation::Own||category==Category::Infantry||!no(&r.organic)||!no(&r.manual){continue 'center;}
                    if category==Category::Vehicle&&no(&r.invulnerable)&&yes(&r.protectable)&&yes(&r.combat)
                        &&w.authority.permits(r.actor,Domain::Forces){
                        let (Some(&incoming),Some(&threat),Some(&engaged),Some(&points))=
                            (r.incoming.known(),r.threat_output.known(),r.engaged.known(),r.points.known())else{continue 'center;};
                        if incoming>0||threat>0||engaged||prepared.contains(&r.actor){
                            let urgency=if incoming>=hp as u64{4}else if incoming>0||threat>0{2}else{1};
                            gain=price.saturating_mul(urgency).saturating_add(i64::from(points));
                        }
                    }
                }
                AreaKind::Mutation=>{
                    if !hit||!yes(&r.ground)||!yes(&r.affected)||category!=Category::Infantry{continue;}
                    if prize||rel!=Relation::Hostile{continue 'center;}
                    if no(&r.invulnerable)&&no(&r.immune)&&yes(&r.mutation_eligible){gain=price.saturating_mul(2);}
                    else if r.mutation_eligible.known().is_none(){continue 'center;}
                }
            }
            if gain>0{benefit=benefit.saturating_add(gain);count+=1;}
        }
        let net=benefit.saturating_sub(risk);
        if net>0&&net>=min_net.max(if kind==AreaKind::Mutation{600}else{1}){
            out.push(Advice{cell:at,key,net,covered:count});
        }
    }
    out.sort_by_key(|a|(std::cmp::Reverse(a.net),std::cmp::Reverse(a.covered),a.cell,a.key));
    out
}
/// A planned offensive Curtain must cover every exact selected actor, not
/// merely a profitable subset of the footprint.
pub(crate) fn covers_prepared(w:&World,source:ActorId,ability:AbilityId,target:CellKey,
    members:&BTreeSet<ActorId>)->bool{
    let Some(o)=current(w,source,ability).filter(|o|o.kind==AreaKind::Curtain)else{return false;};
    let Some((&at,_))=o.admitted.iter().find(|(_,key)|**key==target)else{return false;};
    let Some(effect)=offsets(&o.offsets)else{return false;};
    !members.is_empty()&&members.iter().all(|&a|o.rows.iter().any(|r|r.actor==a&&r.relation.known()==Some(&Relation::Own)
        &&r.category.known()==Some(&Category::Vehicle)&&yes(&r.ground)&&yes(&r.affected)&&yes(&r.protectable)
        &&yes(&r.combat)&&no(&r.manual)&&no(&r.organic)&&no(&r.invulnerable)
        &&includes(at,r.cell,&effect)))
}
