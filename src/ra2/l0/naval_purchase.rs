//! Source-projected subset of Legacy assist/naval.rs::purchase.
//! The adapter must prove contact, compatibility and water reachability;
//! this module does not look up hidden units or authorize attacks.
use std::collections::BTreeSet;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Target {
    pub ty:i64,
    pub district:(u16,u16),
    pub hp:u64,
    pub count:usize,
    pub underwater:bool,
    pub sensed:Option<bool>,
    pub recent:bool,
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Capacity {
    pub connected:bool,
    pub output90_milli:u64,
    pub detector:bool,
}
#[derive(Clone,Debug)]
pub struct Hull {
    pub health_permille:u16,
    pub committed:Option<(i64,(u16,u16))>,
    /// Aligned with the current target list; no inferred reachability.
    pub answers:Vec<Capacity>,
    pub distance:Vec<i32>,
}
#[derive(Clone,Debug)]
pub struct Candidate {
    pub ty:i64,
    pub cost:i64,
    pub owned:usize,
    pub producer:i64,
    pub answers:Vec<Capacity>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Choice {
    pub ty:i64,
    pub cost:i64,
    pub producer:i64,
}
pub fn required(hp:u64)->u64 {hp.max(1).saturating_mul(1000).div_ceil(10)}

/// Mirrors the positive direct-sea marginal-capacity branch: allocate each
/// existing hull to at most one district, then score each purchase by its
/// best single-district contribution, not the sum of unrelated fronts.
/// Shore support, unknown damage, regional producer alternatives and
/// previously tasked sensors are intentionally not invented by this path.
pub fn choose(targets:&[Target],hulls:&[Hull],candidates:&[Candidate],free:i64)->Option<Choice>{
    if free<=0 || targets.is_empty() || targets.iter().any(|t|t.hp==0 || t.count==0) {return None;}
    let keys:BTreeSet<_>=targets.iter().map(|t|(t.ty,t.district)).collect();
    if keys.len()!=targets.len() {return None;}
    let mut output=vec![0u64;targets.len()];
    let mut detected:Vec<_>=targets.iter().map(|t|t.sensed!=Some(false)).collect();
    for h in hulls {
        if h.answers.len()!=targets.len() || h.distance.len()!=targets.len() {return None;}
        if let Some((_,_,_,i))=targets.iter().enumerate().filter_map(|(i,t)|{
            let a=h.answers[i];
            let sensor=t.underwater && a.detector && !detected[i];
            if !a.connected || (a.output90_milli==0 && !sensor) {return None;}
            Some((output[i]>=required(t.hp) && !sensor,
                h.committed!=Some((t.ty,t.district)),h.distance[i],i))
        }).min(){
            let a=h.answers[i];
            output[i]=output[i].saturating_add(a.output90_milli.saturating_mul(u64::from(h.health_permille.min(1000)))/1000);
            detected[i]|=a.detector && targets[i].underwater;
        }
    }
    let urgent=targets.iter().enumerate().any(|(i,t)|t.recent
        && (output[i]<required(t.hp)||t.underwater&&!detected[i]));
    candidates.iter().filter(|c|c.cost>0 && c.cost<=free && c.answers.len()==targets.len())
        .filter_map(|c|{
            let gain=targets.iter().enumerate().filter_map(|(i,t)|{
                let a=c.answers[i];
                if !a.connected {return None;}
                let shot=a.output90_milli.min(required(t.hp).saturating_sub(output[i]));
                let sensor=if t.underwater&&!detected[i]&&a.detector{
                    25_000u64.saturating_mul(t.count as u64)
                }else{0};
                Some(shot.saturating_add(sensor))
            }).max().unwrap_or(0);
            if gain==0{return None;}
            Some(((urgent,gain.saturating_mul(1000)/c.cost as u64,
                std::cmp::Reverse(c.owned),std::cmp::Reverse(c.ty),std::cmp::Reverse(c.producer)),
                Choice{ty:c.ty,cost:c.cost,producer:c.producer}))
        }).max_by_key(|(score,_)|*score).map(|(_,c)|c)
}

/// Native selected naval weapon slot from Legacy combat_capability.rs.
/// Unknown specialized rules do not grant a generic weapon.
pub fn naval_slot(targeting:i32,underwater:bool,organic:bool,unnatural:bool,hover:bool)->Option<usize>{
    match targeting {
        0=>if underwater{None}else{Some(0)},
        1=>Some(usize::from(underwater)),
        2=>underwater.then_some(0),
        3=>Some(usize::from(organic||unnatural)),
        4=>Some(usize::from(!hover&&!organic)),
        6=>None,
        _=>Some(0),
    }
}
