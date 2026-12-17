//! Local ready-contact policy from legacy assist/micro.rs, tactics.rs and
//! behavior/engagement.rs. All eligibility is current and actor-specific.
//! Ranks are not authority; L2 leases and the single Gateway remain decisive.
use crate::core::{ActorId,Domain,Fact,Need,Tick};
use super::{combat::{CombatFrame,TargetPresence},l0::{self,pilot_policy::Preference,
    doctrine_policy::{self,Duty},combat::FireEstimate,intelligence_policy::{self,Assessment,FireEstimateFacts}},
    world::{CellKey,Mode,World}};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_CONTACTS:usize=256;
pub const ENGAGE_WINDOW:Tick=120;
pub const MARCH_COOLDOWN:Tick=60;
pub const REPLACEMENT_TICKS:Tick=600;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Category { Infantry, Vehicle, Aircraft, Building, Other }

#[derive(Clone,Debug)]
pub struct MicroProfile {
    /// Native rule/role/service admission to ordinary local fire. Specialized
    /// non-ordinary contracts must not be converted into generic attacks.
    pub eligible:Fact<bool>,
    pub preference:Fact<Preference>,
    pub duty:Fact<Duty>,
    pub personnel_specialist:Fact<bool>,
    /// Actual current Attack mission, not reload or a remembered command.
    pub native_attack_active:Fact<bool>,
    /// Current effective native Move destination, or a positive absence.
    pub native_move_target:Fact<Option<CellKey>>,
    /// Positive ability to interrupt a current lawful firing cycle; e.g.
    /// no protected burst/siege/service commitment or psychic exclusion.
    pub interrupt_safe:Fact<bool>,
    /// Explicit opt-in to AP015-style voluntary direct shot upgrades.
    pub upgrade_enabled:Fact<bool>,
    pub single_live_weapon:Fact<bool>,
    pub weapon_identity:Fact<i64>,
    /// L0 explicitly admits temporary self-defence on a combat march.
    pub march_fire:Fact<bool>,
}

#[derive(Clone,Debug)]
pub struct MicroContact {
    pub category:Fact<Category>,
    pub native_admitted:Fact<bool>,
    pub contributes:Fact<bool>,
    pub trade_acceptable:Fact<bool>,
    pub approach_safe:Fact<bool>,
    pub invulnerable:Fact<bool>,
    pub protected_prize:Fact<bool>,
    pub controlled_friend:Fact<bool>,
    /// Positive observed directed fire which can reach and hurt this actor.
    pub shooting_me:Fact<bool>,
    pub liberator_or_controller:Fact<bool>,
    pub core_threat:Fact<bool>,
    pub economic_raider:Fact<bool>,
    /// Ready, positive-output friendly guns currently on this visible target.
    pub allied_ready_fire:Fact<u16>,
    pub max_health:Fact<i32>,
    /// Further safeguards for a voluntary upgrade of an existing shot.
    pub attacking_friendly:Fact<bool>,
    pub protected_battery:Fact<bool>,
    /// Current native effective armour multiplier in thousandths.
    pub best_multiplier_milli:Fact<u32>,
    pub fire:Fact<FireEstimate>,
}
#[derive(Clone,Debug)]
pub struct MicroFrame {
    pub observed_at:Tick,
    pub origin:CellKey,
    pub profile:MicroProfile,
    pub contacts:BTreeMap<ActorId,MicroContact>,
}
fn yes(f:&Fact<bool>)->bool{f.known()==Some(&true)}
fn no(f:&Fact<bool>)->bool{f.known()==Some(&false)}

/// None = not opted in. An explicitly stale, oversized or mismatched frame
/// is an error, not permission to fall back to weaker targeting.
fn current(w:&World,a:ActorId,required:bool)->Result<Option<&MicroFrame>,Need>{
    let Some(f)=w.micro.get(&a) else{
        return if required{Err(Need::Observation)}else{Ok(None)};
    };
    let own=w.actors.get(&a).ok_or(Need::Observation)?;
    let combat=CombatFrame::current(w).and_then(|c|c.actors.get(&a)).ok_or(Need::Observation)?;
    if f.observed_at!=w.tick||own.position.known()!=Some(&f.origin)||f.contacts.len()>MAX_CONTACTS
        || !w.authority.permits(a,Domain::Forces)
        || f.profile.native_attack_active.known().is_none()
        || (yes(&f.profile.native_attack_active)&&!combat.native_target.known().is_some_and(|t|t.is_some())) {
        return Err(Need::Observation);
    }
    Ok(Some(f))
}
pub fn march_admitted(w:&World,a:ActorId)->bool{
    w.graph.is_none()&&w.actors.get(&a).and_then(|u|u.movement.known()).is_some_and(|m|m.contains(&Mode::Native))
        &&current(w,a,true).ok().flatten().is_some_and(|f|yes(&f.profile.eligible)&&yes(&f.profile.march_fire))
}
fn rejected(c:&MicroContact)->bool{
    no(&c.native_admitted)||no(&c.contributes)||no(&c.trade_acceptable)
        ||yes(&c.invulnerable)||yes(&c.protected_prize)||yes(&c.controlled_friend)
}
fn legal(c:&MicroContact,ready:bool)->bool{
    yes(&c.native_admitted)&&yes(&c.contributes)&&yes(&c.trade_acceptable)
        &&no(&c.invulnerable)&&no(&c.protected_prize)&&no(&c.controlled_friend)
        &&(ready||yes(&c.approach_safe))
}
/// Same projected gates at the fixed-attack path and L4; a local attack
/// requires actual native readiness, never the historical one-cell chase.
pub(crate) fn permits_attack(w:&World,a:ActorId,t:ActorId,local:bool,required:bool)->Result<(),Need>{
    let combat=CombatFrame::current(w).ok_or(Need::Observation)?;
    let contact=combat.contact(a,t).filter(|p|yes(&p.compatible)).ok_or(Need::Observation)?;
    if local&&!yes(&contact.in_range){return Err(Need::Observation);}
    if let Some(f)=current(w,a,required)?{
        let ready=*contact.in_range.known().ok_or(Need::Observation)?;
        let p=f.contacts.get(&t).ok_or(Need::Observation)?;
        if !yes(&f.profile.eligible)||!legal(p,ready)
            ||matches!(combat.targets.get(&t),Some(TargetPresence::Hostile{health,..}) if health.known().is_some_and(|&v|v<=0)){
            return Err(Need::Observation);
        }
    }
    Ok(())
}
pub(crate) fn native_holds(w:&World,a:ActorId,t:ActorId)->bool{
    current(w,a,false).ok().flatten().is_some_and(|f|yes(&f.profile.native_attack_active))
        &&CombatFrame::current(w).and_then(|c|c.actors.get(&a))
            .is_some_and(|c|c.native_target.known()==Some(&Some(t)))
}
pub(crate) fn native_attack_lost(w:&World,a:ActorId)->bool{
    current(w,a,false).ok().flatten().is_some_and(|f|no(&f.profile.native_attack_active))
}
pub(crate) fn native_move_lost(w:&World,a:ActorId,to:CellKey)->bool{
    current(w,a,false).ok().flatten().is_some_and(|f|f.profile.native_move_target.known().is_some_and(|d|*d!=Some(to)))
}
pub(crate) fn interruption_allowed(w:&World,a:ActorId)->bool{
    match current(w,a,false){Ok(None)=>true,Ok(Some(f))=>yes(&f.profile.interrupt_safe),Err(_)=>false}
}

/// Same legacy special-threat priority. Direct self-defence is a separate
/// first key. Unknown role categories do not masquerade as mobile infantry.
pub fn preference_rank(preference:Preference,category:Category,personnel:bool)->u8{
    if personnel{return match category{Category::Infantry=>0,
        Category::Vehicle|Category::Aircraft=>1,Category::Building=>3,Category::Other=>2};}
    match preference{
        Preference::Any=>0,
        Preference::Armour=>u8::from(!matches!(category,Category::Vehicle|Category::Aircraft)),
        Preference::Air=>u8::from(category!=Category::Aircraft),
    }
}
pub fn target_rank(preference:u8,liberation:bool,economic:bool,focus:bool)->u8{
    if liberation{0}else if economic{1}else if focus{2}else{preference.saturating_add(3)}
}
/// AP015 positive modeled direct shot. Special/uncertain effects are not
/// weak guns and never authorize a voluntary switch on a guessed estimate.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct DirectShot{pub finish:Tick,pub rate:u64,pub volleys:u32}
impl DirectShot{
    pub fn read(f:FireEstimate,hp:i32)->Option<Self>{
        if f.volley_milli==0||f.uncertain||hp<=0{return None;}
        Some(Self{finish:f.finish_ticks(hp)?,rate:f.output90_milli,volleys:f.shots_to_finish(hp)})
    }
    pub fn slow(self)->bool{self.finish>intelligence_policy::SLOW_TICKS&&self.volleys>1}
    pub fn decisively_improves(self,old:Self)->bool{
        old.slow()&&self.finish<=REPLACEMENT_TICKS
            &&self.rate>=old.rate.saturating_mul(2)&&old.finish>=self.finish.saturating_mul(3)
    }
}
fn assessment(f:Option<FireEstimate>,hp:Option<i32>)->(u8,u32){
    let (Some(f),Some(hp))=(f,hp)else{return (0,u32::MAX);};
    let info=FireEstimateFacts{uncertain:f.uncertain,finish_ticks:f.finish_ticks(hp),
        shots_to_finish:f.shots_to_finish(hp),output90_milli:f.output90_milli};
    (u8::from(intelligence_policy::assess(true,info,hp)==Assessment::Slow),info.shots_to_finish)
}
fn squared(a:(i32,i32),b:(i32,i32))->u128{
    let x=i128::from(a.0)-i128::from(b.0);let y=i128::from(a.1)-i128::from(b.1);
    (x*x+y*y) as u128
}

/// No strategic objective can be created here. Guard/escort stay in their
/// existing radius; screen is already stationed and only fires in place.
#[derive(Clone,Copy,Debug)]
pub enum Scope{Guard((i32,i32)),Escort{protectee:ActorId,xy:(i32,i32)},Screen(ActorId),March}
impl Scope{
    pub(crate) fn permits(self,from:(i32,i32),t:ActorId,xy:(i32,i32))->bool{
        match self{
            Self::Guard(anchor)=>l0::distance(anchor,from)<=6&&l0::distance(anchor,xy)<=6,
            Self::Escort{protectee,xy:protected}=>protectee!=t&&l0::distance(protected,from)<=4&&l0::distance(protected,xy)<=6,
            Self::Screen(site)=>site!=t,
            Self::March=>true,
        }
    }
}
#[derive(Clone,Copy,Debug)]
struct Candidate{
    target:ActorId,category:Category,emergency:u8,rank:u8,slow:u8,volleys:u32,
    distance:u128,direct:Option<DirectShot>,
}
impl Candidate{
    fn key(self)->(bool,u8,u8,u8,u32,bool,u128,ActorId){
        (self.emergency!=0,self.rank.min(2),if self.rank<2{0}else{self.slow},
            self.rank,self.volleys,self.category==Category::Building,self.distance,self.target)
    }
}
fn candidate(f:&MicroFrame,c:&CombatFrame,a:ActorId,t:ActorId,xy:(i32,i32),from:(i32,i32))->Option<Candidate>{
    let p=f.contacts.get(&t)?;
    if !legal(p,true)||!c.contact(a,t).is_some_and(|x|yes(&x.compatible)&&yes(&x.in_range)){return None;}
    let category=*p.category.known()?;
    let liberation=*p.liberator_or_controller.known()?;
    let economic=*p.economic_raider.known()?;
    let shooting=*p.shooting_me.known()?;
    let core=*p.core_threat.known()?;
    let hp=match c.targets.get(&t)?{TargetPresence::Hostile{health,..}=>health.known().copied(),_=>None};
    if hp.is_some_and(|v|v<=0){return None;}
    let focus=category!=Category::Infantry&&p.allied_ready_fire.known().is_some_and(|&n|n>=2)
        &&hp.zip(p.max_health.known().copied()).is_some_and(|(h,m)|m>0&&h<=m&&i64::from(h)*2>i64::from(m));
    let preference=preference_rank(*f.profile.preference.known()?,category,*f.profile.personnel_specialist.known()?);
    let penalty=doctrine_policy::preference_penalty(*f.profile.duty.known()?,f64::from(*p.best_multiplier_milli.known()?)/1000.0);
    let rank=target_rank(preference.saturating_add(penalty),liberation||core,economic,focus);
    let (slow,volleys)=assessment(p.fire.known().copied(),hp);
    let emergency=if shooting{0}else if liberation||core{1}else if economic{2}else{3};
    Some(Candidate{target:t,category,emergency,rank,slow:if yes(&f.profile.upgrade_enabled){slow}else{0},
        volleys,distance:squared(xy,from),direct:p.fire.known().copied().zip(hp).and_then(|(fire,h)|DirectShot::read(fire,h))})
}
fn upgrade(f:&MicroFrame,c:&super::combat::CombatActor,old:Candidate,new:Candidate)->bool{
    let Some(p)=f.contacts.get(&old.target)else{return false;};
    let Some(q)=f.contacts.get(&new.target)else{return false;};
    yes(&f.profile.upgrade_enabled)&&yes(&f.profile.single_live_weapon)
        &&f.profile.weapon_identity.known().zip(c.weapon_identity.known()).is_some_and(|(a,b)|a==b)
        &&old.emergency==3&&new.emergency==3&&new.category!=Category::Building
        &&no(&p.attacking_friendly)&&no(&p.protected_battery)&&no(&q.controlled_friend)
        &&old.direct.zip(new.direct).is_some_and(|(old,new)|new.decisively_improves(old))
}

/// Legacy local ranking, then native-ready continuity. With no opt-in
/// projection retain previous nearest-ready selection and compatibility.
pub(crate) fn local(w:&World,a:ActorId,scope:Scope,required:bool,excluded:&BTreeSet<ActorId>)
    ->Result<Option<ActorId>,Need>{
    let c=CombatFrame::current(w).ok_or(Need::Observation)?;
    let unit=w.actors.get(&a).ok_or(Need::Observation)?;
    unit.position.known().ok_or(Need::Observation)?;
    let from=unit.xy.ok_or(Need::Observation)?;
    let native=c.actors.get(&a).ok_or(Need::Observation)?;
    let f=current(w,a,required)?;
    let visible=|t:ActorId|->Option<(i32,i32)>{
        let xy=c.hostile_xy(t)?;
        (!excluded.contains(&t)&&scope.permits(from,t,xy)
            &&c.contact(a,t).is_some_and(|p|yes(&p.compatible)&&yes(&p.in_range))).then_some(xy)
    };
    let Some(f)=f else{
        return Ok(native.contacts.keys().filter_map(|&t|Some((l0::distance(from,visible(t)?),t))).min().map(|(_,t)|t));
    };
    if !yes(&f.profile.eligible)||(matches!(scope,Scope::March)&&!yes(&f.profile.march_fire)){
        return Err(Need::Observation);
    }
    if f.profile.preference.known().is_none()||f.profile.duty.known().is_none()
        ||f.profile.personnel_specialist.known().is_none(){return Err(Need::Observation);}
    let valid:Vec<_>=f.contacts.keys().filter_map(|&t|candidate(f,c,a,t,visible(t)?,from)).collect();
    if yes(&f.profile.native_attack_active){
        if let Some(old)=native.native_target.known().copied().flatten(){
            // Do not change a verified currently ready mission because the
            // prior target's detailed projection or ranking is missing.
            if visible(old).is_some()&&!valid.iter().any(|x|x.target==old)
                &&!f.contacts.get(&old).is_some_and(rejected){return Err(Need::Observation);}
        }
    }
    let Some(best)=valid.iter().copied().min_by_key(|x|x.key())else{return Ok(None);};
    if yes(&f.profile.native_attack_active){
        if let Some(old)=native.native_target.known().copied().flatten()
            .and_then(|t|valid.iter().copied().find(|x|x.target==t)){
            if old.target!=best.target{
                // Emergency may displace an ordinary shot. If the current
                // native cycle is protected, wait rather than poke its ROF.
                if !yes(&f.profile.interrupt_safe)
                    || (best.emergency>=old.emergency&&!upgrade(f,native,old,best)){
                    return Ok(Some(old.target));
                }
            }
        }
    }
    Ok(Some(best.target))
}

/// Finite per-task-revision self-defence window with a march cooldown. This
/// never credits unrelated fire as Reach progress or changes the destination.
#[derive(Clone,Debug,Default)]
pub(crate) struct March{
    until:Option<Tick>,
    cooldown_until:Tick,
}
impl March{
    pub(crate) fn choose(&mut self,w:&World,a:ActorId,excluded:&BTreeSet<ActorId>)
        ->Result<Option<ActorId>,Need>{
        let f=current(w,a,true)?.ok_or(Need::Observation)?;
        let protected=yes(&f.profile.native_attack_active)&&!yes(&f.profile.interrupt_safe);
        if no(&f.profile.eligible)||no(&f.profile.march_fire){
            if protected{return Err(Need::Observation);}
            self.until=None;self.cooldown_until=w.tick.saturating_add(MARCH_COOLDOWN);
            return Ok(None);
        }
        if !march_admitted(w,a){return Err(Need::Observation);}
        if let Some(until)=self.until{
            if w.tick>=until{
                if protected{return Err(Need::Observation);}
                self.until=None;self.cooldown_until=w.tick.saturating_add(MARCH_COOLDOWN);
                return Ok(None);
            }
        }
        if w.tick<self.cooldown_until{
            return if protected{Err(Need::Observation)}else{Ok(None)};
        }
        let target=local(w,a,Scope::March,true,excluded)?;
        match (target,self.until){
            (Some(_),None)=>self.until=Some(w.tick.saturating_add(ENGAGE_WINDOW)),
            (None,_) if protected=>return Err(Need::Observation),
            (None,Some(_))=>{self.until=None;self.cooldown_until=w.tick.saturating_add(MARCH_COOLDOWN);}
            _=>{},
        }
        Ok(target)
    }
}
