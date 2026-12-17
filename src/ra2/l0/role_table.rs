//! Adapted from legacy rules/unit_role.rs: shared fighting ceiling,
//! separate job ceilings, best alternative weapon per role.
use crate::core::Fact;
use crate::ra2::{composition::Weights,production::ProductType};
use std::collections::BTreeMap;
#[derive(Clone,Debug)]
pub struct RawRoleProfile {
    pub purchasable:Fact<bool>,
    /// Direct modeled output against actual target cohorts, in common units.
    /// Order: infantry, vehicle, air, structure, artillery, scout, support.
    pub aim:[Fact<u64>;7],
}
/// A missing eligible profile invalidates the common scale. Explicitly
/// non-purchasable types never set the ceiling.
pub fn normalize(raw:&BTreeMap<ProductType,RawRoleProfile>)->Option<BTreeMap<ProductType,Weights>>{
    let mut ceiling=[0u64;7];
    for p in raw.values(){
        if !*p.purchasable.known()?{continue;}
        for i in 0..7{
            let v=*p.aim[i].known()?;
            let j=if i<5{0}else{i};
            ceiling[j]=ceiling[j].max(v);
        }
    }
    let mut result=BTreeMap::new();
    for (&id,p) in raw{
        if p.purchasable.known()!=Some(&true){continue;}
        let mut weights=[0u16;7];
        for i in 0..7{
            let v=*p.aim[i].known()?;
            let c=ceiling[if i<5{0}else{i}];
            if c>0{weights[i]=((u128::from(v)*1000)/u128::from(c)).min(1000) as u16;}
        }
        result.insert(id,weights);
    }
    Some(result)
}
/// Mutually exclusive direct weapons: maximum per cohort, never sum.
/// Unknown alternative prevents claiming a complete profile.
pub fn best_alternatives(weapons:&[[Fact<u64>;5]])->Option<[u64;5]>{
    let mut best=[0;5];
    for weapon in weapons{
        for i in 0..5{best[i]=best[i].max(*weapon[i].known()?);}
    }
    Some(best)
}

use super::combat::{WeaponFacts,TargetFacts,WeaponMatch,weapon_match};
/// Each entry is one alternative weapon evaluated against a representative
/// target in a cohort. Armour interaction is specific to that target.
#[derive(Clone,Debug)]
pub struct CohortWeapon {
    pub matches:Vec<(WeaponFacts,TargetFacts)>,
    pub arcing:Fact<bool>,
}
/// Mean output across a nonempty, explicitly supplied cohort. Unknown
/// effects cannot be silently credited as ordinary damage.
pub fn cohort_output(w:&CohortWeapon)->Fact<u64>{
    if w.matches.is_empty(){return Fact::Unknown;}
    let mut sum=0u128;
    for (weapon,target) in &w.matches{
        match weapon_match(weapon,*target){
            WeaponMatch::Direct(f)=>sum+=u128::from(f.output90_milli),
            WeaponMatch::Incompatible=>{},
            WeaponMatch::Unmodeled(_)=>return Fact::Unknown,
        }
    }
    Fact::Known((sum/w.matches.len() as u128).min(u64::MAX as u128) as u64)
}
/// Legacy artillery weighting: effective payload times range / six cells,
/// with 1.5 multiplier for arcing. Only modeled ground output qualifies.
pub fn artillery(payload:u64,range:i32,arcing:Fact<bool>)->Fact<u64>{
    if payload==0||range<=1536{return Fact::Known(0);}
    let Some(&arc)=arcing.known() else{return Fact::Unknown;};
    let n=u128::from(payload)*range as u128*if arc{3}else{2};
    Fact::Known((n/3072).min(u64::MAX as u128) as u64)
}
/// Build a profile from four target cohorts per alternative weapon.
/// Empty alternatives mean positively known absence of weapons; missing
/// cohort observations must instead be represented by empty matches.
pub fn assess(purchasable:Fact<bool>,weapons:&[[CohortWeapon;4]],
    scout:Fact<u64>,support:Fact<u64>)->RawRoleProfile{
    let mut alternatives=Vec::new();
    for weapon in weapons{
        let outputs=weapon.each_ref().map(cohort_output);
        let mut art=Fact::Known(0);
        for i in [0,1,3]{
            let Some(&payload)=outputs[i].known() else{art=Fact::Unknown;break;};
            if payload==0{continue;}
            // A cohort must refer to one weapon with a consistent range.
            let mut ranges=weapon[i].matches.iter().map(|(w,_)|w.range_leptons);
            let Some(Some(range))=ranges.next() else{art=Fact::Unknown;break;};
            if !ranges.all(|r|r==Some(range)){art=Fact::Unknown;break;}
            let value=artillery(payload,range,weapon[i].arcing.clone());
            match (art.known(),value.known()){
                (Some(&a),Some(&b))=>art=Fact::Known(a.max(b)),
                _=>{art=Fact::Unknown;break;}
            }
        }
        alternatives.push([outputs[0].clone(),outputs[1].clone(),outputs[2].clone(),outputs[3].clone(),art]);
    }
    let combat=best_alternatives(&alternatives);
    let mut aim=std::array::from_fn(|_|Fact::Unknown);
    if let Some(values)=combat{for i in 0..5{aim[i]=Fact::Known(values[i]);}}
    aim[5]=scout;aim[6]=support;
    RawRoleProfile{purchasable,aim}
}
