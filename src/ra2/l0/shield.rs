//! Protection-duration estimates adapted from legacy assist/super_ops.rs.
use crate::core::{ActorId,Fact,Tick,Domain};
use crate::ra2::world::World;
use std::collections::{BTreeMap,BTreeSet};

pub fn protected_budget(duration:u64,travel:u64,combat:u64)->bool{
    travel.saturating_mul(2).saturating_add(combat).saturating_add(90)<=duration
}

// Effective output is intentionally discounted, as in other local trade
// models. This is an estimate, not a native damage/route guarantee.
pub fn combat_ticks(hp:i32,output:u64)->Option<u64>{
    let effective=output.saturating_mul(65)/100;
    (hp>0&&effective>0).then(||(hp as u64).saturating_mul(90_000).div_ceil(effective))
}

/// Recompute the shared finish time after any member cannot afford the
/// approach, combat and exit. Removed participants cannot donate output.
pub fn sustainable_shield_group(hp:i32,mut budget:BTreeMap<ActorId,(u64,u64,u64)>)->BTreeSet<ActorId>{
    loop{
        let output=budget.values().map(|(fire,_,_)|*fire).fold(0u64,u64::saturating_add);
        let Some(finish)=combat_ticks(hp,output)else{return BTreeSet::new();};
        let before=budget.len();
        budget.retain(|_,(_,remaining,base)|*remaining>base.saturating_add(finish));
        if budget.len()==before{return budget.into_keys().collect();}
        if budget.is_empty(){return BTreeSet::new();}
    }
}


#[derive(Clone,Debug)]
pub struct ShieldMember {
    pub output:Fact<u64>,
    pub remaining:Fact<Tick>,
    pub approach:Fact<Tick>,
    pub withdrawal:Fact<Tick>,
    pub compatible:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct ShieldSurvey {
    pub observed_at:Tick,
    pub target:ActorId,
    pub hp:Fact<i32>,
    pub members:BTreeMap<ActorId,ShieldMember>,
}
/// A conservative feasible subset, not a composite Actor or a damage guarantee.
/// Unknown participants contribute no output. Each retains its own exit budget.
pub fn feasible(w:&World,s:&ShieldSurvey)->BTreeSet<ActorId>{
    if s.observed_at!=w.tick{return BTreeSet::new();}
    let Some(&hp)=s.hp.known() else{return BTreeSet::new();};
    let mut budget=BTreeMap::new();
    for (&id,m) in &s.members{
        if id==s.target||id.session!=s.target.session||!w.actors.contains_key(&id)
            ||!w.authority.permits(id,Domain::Forces)||m.compatible.known()!=Some(&true){continue;}
        let (Some(&fire),Some(&remaining),Some(&approach),Some(&withdrawal))=
            (m.output.known(),m.remaining.known(),m.approach.known(),m.withdrawal.known())
            else{continue;};
        if fire==0{continue;}
        budget.insert(id,(fire,remaining,approach.saturating_add(withdrawal).saturating_add(90)));
    }
    sustainable_shield_group(hp,budget)
}
/// Local withdrawal threshold. Unknown route or protection state is not
/// permission to continue a protected attack.
pub fn withdrawal_due(remaining:Fact<Tick>,exit:Fact<Tick>)->bool{
    match (remaining.known(),exit.known()){
        (Some(&r),Some(&e))=>r<=e.saturating_add(90),
        _=>true,
    }
}
