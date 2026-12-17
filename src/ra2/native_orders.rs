//! Current native admission shared by Forces actions, adapted from
//! assist/orders/common.rs. These facts supplement, never replace, domain
//! receipt/route gates. Unknown is not permission once a task opts in.
use crate::core::{ActorId,Domain,Fact,Tick};
use super::{combat::CombatFrame,world::{Action,CellKey,Mode,World}};
use std::collections::BTreeMap;
pub const MAX_PROOFS:usize=4096;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Service{Capture(ActorId),Board(ActorId),Unload(ActorId,CellKey),Mining(ActorId),Pack,Deploy(CellKey),Other}
#[derive(Clone,Debug)]
pub struct NativeCell{
    pub xy:(u16,u16),pub admitted:Fact<bool>,pub reachable:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct AttackProof{
    pub admitted:Fact<bool>,pub hurts:Fact<bool>,pub doctrine_ok:Fact<bool>,
    pub air_safe:Fact<bool>,pub visible:Fact<bool>,pub invulnerable:Fact<bool>,
    pub protected:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct ObjectProof{pub admitted:Fact<bool>,pub approach_safe:Fact<bool>}
#[derive(Clone,Debug)]
pub struct OrderFrame{
    pub observed_at:Tick,pub origin:CellKey,pub extent:(u16,u16),
    pub orderable:Fact<bool>,pub manual:Fact<bool>,pub spawned:Fact<bool>,
    pub factory_handoff:Fact<bool>,pub warping:Fact<bool>,
    pub yard_maker:Fact<bool>,pub disposable:Fact<bool>,pub bomb_planter:Fact<bool>,
    pub aircraft:Fact<bool>,pub ammo_ready:Fact<bool>,
    pub service:Fact<Option<Service>>,
    pub native_target:Fact<Option<ActorId>>,pub native_move_target:Fact<Option<CellKey>>,
    pub hold_supported:Fact<bool>,pub pack_supported:Fact<bool>,pub deploy_supported:Fact<bool>,
    pub cells:BTreeMap<CellKey,NativeCell>,pub attacks:BTreeMap<ActorId,AttackProof>,
    pub objects:BTreeMap<ActorId,ObjectProof>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Gate{Allow,Wait,Blocked}
fn yes(f:&Fact<bool>)->bool{f.known()==Some(&true)}
fn no(f:&Fact<bool>)->bool{f.known()==Some(&false)}
pub fn current(w:&World,a:ActorId)->Option<&OrderFrame>{
    let f=w.native_orders.get(&a)?;
    let own=w.actors.get(&a)?;
    let (x,y)=own.xy?;
    let xy=u16::try_from(x).ok().zip(u16::try_from(y).ok())?;
    if xy.0>=f.extent.0||xy.1>=f.extent.1{return None;}
    if w.graph.is_some()||f.observed_at!=w.tick||!w.authority.permits(a,Domain::Forces)
        ||own.position.known()!=Some(&f.origin)
        ||f.extent.0==0||f.extent.1==0||f.cells.len()>MAX_PROOFS
        ||f.attacks.len()>MAX_PROOFS||f.objects.len()>MAX_PROOFS{return None;}
    Some(f)
}
fn cell(f:&OrderFrame,c:CellKey,walk:bool)->bool{
    f.cells.get(&c).is_some_and(|p|p.xy.0<f.extent.0&&p.xy.1<f.extent.1
        &&yes(&p.admitted)&&(!walk||yes(&p.reachable)))
}
fn object(f:&OrderFrame,a:ActorId,t:ActorId)->bool{
    a!=t&&a.session==t.session&&f.objects.get(&t).is_some_and(|p|yes(&p.admitted)&&yes(&p.approach_safe))
}
pub fn check(w:&World,a:ActorId,action:&Action,required:bool)->Gate{
    use Gate::*;
    use Action::*;
    if !required&&!w.native_orders.contains_key(&a){return Allow;}
    let Some(f)=current(w,a)else{return Blocked;};
    if !yes(&f.orderable)||!no(&f.manual)||!yes(&f.spawned)||!yes(&f.factory_handoff)||!no(&f.warping){
        return Blocked;
    }
    let Some(service)=f.service.known()else{return Blocked;};
    // Current native service ownership also vetoes unrelated commands.
    // Non-idempotent repeat remains governed by the existing receipt books.
    if let Some(service)=service{
        let matching=match (service,action){
            (Service::Capture(t),Capture{target}) if t==target=>return Wait,
            (Service::Board(t),Board{carrier}) if t==carrier=>return Wait,
            (Service::Unload(p,c),Unload{passenger,destination}) if p==passenger&&c==destination=>return Wait,
            (Service::Mining(r),Harvest{refinery,..}|ReturnOre{refinery})=>r==refinery,
            (Service::Pack,Pack)=>return Wait,
            (Service::Deploy(c),Deploy{attempt}) if *c==attempt.site=>return Wait,
            _=>false,
        };
        if !matching{return Blocked;}
    }
    match action{
        Move{to,mode} if *mode==Mode::Native&&cell(f,*to,true)=>{
            if f.native_move_target.known()==Some(&Some(*to)){Wait}else{Allow}
        }
        Attack{target}=>{
            if !no(&f.yard_maker)||!no(&f.disposable)||!no(&f.bomb_planter)
                ||!(no(&f.aircraft)||(yes(&f.aircraft)&&yes(&f.ammo_ready))){return Blocked;}
            let Some(c)=CombatFrame::current(w)else{return Blocked;};
            if !c.contact(a,*target).is_some_and(|p|yes(&p.compatible))
                ||!f.attacks.get(target).is_some_and(|p|yes(&p.admitted)&&yes(&p.hurts)&&yes(&p.doctrine_ok)
                    &&yes(&p.air_safe)&&yes(&p.visible)&&no(&p.invulnerable)&&no(&p.protected)){
                return Blocked;
            }
            let (Some(native),Some(combat))=(f.native_target.known(),c.actors.get(&a).and_then(|p|p.native_target.known()))
                else{return Blocked;};
            if native!=combat{return Blocked;}
            if *native==Some(*target){Wait}else{Allow}
        }
        Hold if yes(&f.hold_supported)&&no(&f.yard_maker)&&no(&f.disposable)&&no(&f.bomb_planter)=>Allow,
        Breach{wall} if cell(f,*wall,false)&&no(&f.yard_maker)&&no(&f.disposable)&&no(&f.bomb_planter)=>Allow,
        Capture{target} if object(f,a,*target)=>Allow,
        Board{carrier} if object(f,a,*carrier)=>Allow,
        Unload{passenger,destination} if object(f,a,*passenger)&&cell(f,*destination,false)=>Allow,
        Harvest{refinery,cell:c} if object(f,a,*refinery)&&cell(f,*c,true)=>Allow,
        ReturnOre{refinery} if object(f,a,*refinery)=>Allow,
        Pack if yes(&f.pack_supported)=>Allow,
        Deploy{attempt} if attempt.maker==a&&yes(&f.deploy_supported)&&cell(f,attempt.site,false)=>Allow,
        _=>Blocked,
    }
}
pub fn native_move_lost(w:&World,a:ActorId,to:CellKey)->bool{
    current(w,a).and_then(|f|f.native_move_target.known()).is_some_and(|d|*d!=Some(to))
}
