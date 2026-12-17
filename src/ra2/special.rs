//! Opt-in actor-local psychic response and one-cell native crush, adapted
//! from assist/tactics.rs, micro.rs and safety.rs. No ownership or independent
//! objective lives here; positive rule/observation facts are mandatory.
use crate::core::{ActorId,ActorOutput,Domain,Fact,Need,Task,Tick};
use super::{combat::CombatFrame,l0::site_risk::{self,Cell,Envelope},micro,world::*};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_CONTROLLERS:usize=128;
pub const MAX_POSTS:usize=128;
pub const MAX_ESCAPES:u8=2;
pub const ESCAPE_WINDOW:Tick=90;
pub const ESCAPE_COOLDOWN:Tick=150;

#[derive(Clone,Debug)]
pub struct ControllerContact {
    pub xy:Cell,
    /// Resolved current native control weapon radius (cells), not direct DPS.
    pub reach:Fact<u16>,
    pub operational:Fact<bool>,
    pub affects_actor:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct NativePost {
    pub xy:Cell,
    pub reachable:Fact<bool>,
    /// Current actual native leg clears other threats and service constraints.
    /// For emergency egress this certifies an outward leg, not invulnerability.
    pub safe_leg:Fact<bool>,
    pub safe_destination:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct CrushContact {
    pub cell:CellKey,
    pub xy:Cell,
    pub native_crushes:Fact<bool>,
    pub visible_cell:Fact<bool>,
    pub walkable:Fact<bool>,
    pub reachable:Fact<bool>,
    pub safe_leg:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct SpecialFrame {
    pub observed_at:Tick,
    pub origin:CellKey,
    pub extent:Cell,
    /// Complete current legal controller survey, not hidden map knowledge.
    pub complete:Fact<bool>,
    pub ground_mobile:Fact<bool>,
    pub deployed:Fact<bool>,
    pub immune:Fact<bool>,
    pub native_orderable:Fact<bool>,
    /// Positive emergency move interrupt permission for the current mission.
    pub emergency_interrupt:Fact<bool>,
    pub can_crush:Fact<bool>,
    pub controllers:BTreeMap<ActorId,ControllerContact>,
    pub posts:BTreeMap<CellKey,NativePost>,
    /// Exact current ready, stationary safe shot candidates against a controller.
    pub stationary_counter:BTreeMap<ActorId,Fact<bool>>,
    /// Certified current native approach to exact hostile target; bound by
    /// actor origin/tick and CombatFrame's target position.
    pub approaches:BTreeMap<ActorId,Fact<bool>>,
    pub crush:BTreeMap<ActorId,CrushContact>,
    pub native_move_target:Fact<Option<CellKey>>,
}
fn yes(f:&Fact<bool>)->bool{f.known()==Some(&true)}
fn no(f:&Fact<bool>)->bool{f.known()==Some(&false)}
fn cell(xy:(i32,i32))->Option<Cell>{u16::try_from(xy.0).ok().zip(u16::try_from(xy.1).ok())}
fn inside(p:Cell,extent:Cell)->bool{p.0<extent.0&&p.1<extent.1}
fn from(w:&World,a:ActorId)->Option<Cell>{cell(w.actors.get(&a)?.xy?)}
fn current(w:&World,a:ActorId)->Option<&SpecialFrame>{
    let f=w.special.get(&a)?;
    let unit=w.actors.get(&a)?;
    let c=CombatFrame::current(w)?;
    let at=from(w,a)?;
    if f.observed_at!=w.tick||unit.position.known()!=Some(&f.origin)||!inside(at,f.extent)
        ||!w.authority.permits(a,Domain::Forces)||!yes(&f.complete)||!yes(&f.native_orderable)
        ||!yes(&f.ground_mobile)||!no(&f.deployed)||f.immune.known().is_none()
        ||!unit.movement.known().is_some_and(|m|m.contains(&Mode::Native))
        ||f.controllers.len()>MAX_CONTROLLERS||f.posts.len()>MAX_POSTS
        ||f.stationary_counter.len()>MAX_CONTROLLERS||f.approaches.len()>MAX_POSTS||f.crush.len()>MAX_POSTS
        ||!f.controllers.iter().all(|(&id,t)|id!=a&&a.session==id.session
            &&c.hostile_xy(id).and_then(cell)==Some(t.xy)&&inside(t.xy,f.extent)
            &&t.operational.known().is_some()&&t.affects_actor.known().is_some()
            &&(!yes(&t.operational)||!yes(&t.affects_actor)||t.reach.known().is_some())){
        return None;
    }
    Some(f)
}
pub fn admitted(w:&World,a:ActorId)->bool{
    current(w,a).is_some()&&w.graph.is_none()
}
fn guns(f:&SpecialFrame)->impl Iterator<Item=(ActorId,Cell,i32)>+'_{
    f.controllers.iter().filter_map(move |(&id,t)|{
        if yes(&f.immune)||!yes(&t.operational)||!yes(&t.affects_actor){return None;}
        Some((id,t.xy,i32::from(*t.reach.known()?)))
    })
}
fn cover(f:&SpecialFrame,at:Cell)->Option<(ActorId,Cell,i32)>{
    guns(f).filter(|(_,p,r)|site_risk::cell_distance(at,*p)<=r.saturating_add(1))
        .min_by_key(|(id,p,_)|(site_risk::cell_distance(at,*p),*id))
}
fn corridor_clear(f:&SpecialFrame,at:Cell,to:Cell)->bool{
    guns(f).all(|(_,p,r)|!site_risk::path_enters_control_box(at,to,p,r.saturating_add(2)))
}
fn post_valid(f:&SpecialFrame,p:&NativePost)->bool{
    inside(p.xy,f.extent)&&yes(&p.reachable)&&yes(&p.safe_leg)&&yes(&p.safe_destination)
}
fn escape_valid(f:&SpecialFrame,at:Cell,to:CellKey)->bool{
    let Some((_,nearest,_))=cover(f,at)else{return false;};
    let Some(p)=f.posts.get(&to)else{return false;};
    // Every threatening box is checked, not just the closest. One cell
    // buffer is used for standing; true outward exits may begin within it.
    let hard:Vec<_>=guns(f).map(|(_,p,r)|Envelope{at:p,reach:r.saturating_add(1)}).collect();
    post_valid(f,p)&&p.xy!=at&&cover(f,p.xy).is_none()
        &&site_risk::cell_distance(p.xy,nearest)>site_risk::cell_distance(at,nearest)
        &&site_risk::safe_leg(&hard,at,p.xy,true)
}
fn escape_rank(at:Cell,threat:Cell,to:Cell)->Option<(i32,i32,Cell)>{
    let dx=i32::from(to.0)-i32::from(at.0);let dy=i32::from(to.1)-i32::from(at.1);
    let step=dx.abs().max(dy.abs());
    // Legacy egress steps 6,8,10,12,14 in eight directions.
    if !matches!(step,6|8|10|12|14)||(dx!=0&&dx.abs()!=step)||(dy!=0&&dy.abs()!=step){return None;}
    let ox=(i32::from(at.0)-i32::from(threat.0)).signum();
    let oy=(i32::from(at.1)-i32::from(threat.1)).signum();
    Some(((dx.signum()-ox).abs()+(dy.signum()-oy).abs(),step,to))
}
/// Re-evaluated in L4; continuation of an approved egress still needs
/// fresh native proof from the new origin. Never manufacture a CellKey.
pub(crate) fn permits_evade(w:&World,a:ActorId,to:CellKey)->bool{
    current(w,a).zip(from(w,a)).is_some_and(|(f,at)|yes(&f.emergency_interrupt)
        &&escape_valid(f,at,to))
}
pub(crate) fn native_move_lost(w:&World,a:ActorId,to:CellKey)->bool{
    current(w,a).is_some_and(|f|f.native_move_target.known().is_some_and(|d|*d!=Some(to)))
}
fn goal_allows(t:&Task<Goal>,target:ActorId)->bool{
    match &t.spec.goal{Goal::Attack{target:exact,..}=>*exact==target,Goal::Reach{..}=>true,_=>false}
}
/// Fire only from the one-cell warning band, outside actual control reach,
/// with current modeled direct output and a native-ready stationary witness.
/// Counter fire during an explicit Attack never changes its target.
pub(crate) fn permits_counter(w:&World,t:&Task<Goal>,target:ActorId)->bool{
    let a=t.spec.actor;
    let Some((f,at))=current(w,a).zip(from(w,a))else{return false;};
    let Some((nearest,xy,reach))=cover(f,at)else{return false;};
    if !goal_allows(t,target)||nearest!=target||reach<=0||site_risk::cell_distance(at,xy)<=reach
        ||guns(f).any(|(_,p,r)|site_risk::cell_distance(at,p)<=r)
        ||!f.stationary_counter.get(&target).is_some_and(yes)
        ||(!micro::native_holds(w,a,target)&&!micro::interruption_allowed(w,a))
        ||micro::permits_attack(w,a,target,true,true).is_err(){return false;}
    w.micro.get(&a).and_then(|m|m.contacts.get(&target)).is_some_and(|p|
        matches!(p.category.known(),Some(micro::Category::Infantry|micro::Category::Vehicle|micro::Category::Aircraft))
        &&p.fire.known().is_some_and(|fire|!fire.uncertain&&fire.output90_milli>0
            &&fire.direct_reach_cells>reach))
}
/// Exact one-cell crush step for the already assigned Attack target, not a
/// fresh pursuit. The native engine performs the interaction, not this layer.
pub(crate) fn permits_crush(w:&World,t:&Task<Goal>,target:ActorId,to:CellKey)->bool{
    let a=t.spec.actor;
    let Some((f,at))=current(w,a).zip(from(w,a))else{return false;};
    if !matches!(&t.spec.goal,Goal::Attack{target:exact,..} if *exact==target)
        ||a==target||a.session!=target.session||!yes(&f.can_crush)||cover(f,at).is_some(){return false;}
    let Some(p)=f.crush.get(&target)else{return false;};
    if to!=p.cell||p.cell==f.origin||!inside(p.xy,f.extent)||site_risk::cell_distance(at,p.xy)!=1
        ||!yes(&p.native_crushes)||!yes(&p.visible_cell)||!yes(&p.walkable)||!yes(&p.reachable)||!yes(&p.safe_leg)
        ||!corridor_clear(f,at,p.xy){return false;}
    let Some(c)=CombatFrame::current(w)else{return false;};
    if c.hostile_xy(target).and_then(cell)!=Some(p.xy){return false;}
    // The L2 fixed Attack was admitted separately; this movement does not
    // require gun readiness, but current exact victim protection and native
    // crush compatibility must be positively certified.
    let Some(m)=w.micro.get(&a).filter(|m|m.observed_at==w.tick&&m.origin==f.origin
        &&m.contacts.len()<=micro::MAX_CONTACTS)else{return false;};
    yes(&m.profile.eligible)&&m.profile.native_attack_active.known()==Some(&false)
        &&m.contacts.get(&target).is_some_and(|v|v.category.known()==Some(&micro::Category::Infantry)
            &&yes(&v.native_admitted)&&no(&v.invulnerable)&&no(&v.controlled_friend)&&no(&v.protected_prize))
}
pub(crate) fn permits_primary_move(w:&World,a:ActorId,to:CellKey)->bool{
    current(w,a).zip(from(w,a)).is_some_and(|(f,at)|cover(f,at).is_none()
        &&f.posts.get(&to).is_some_and(|p|post_valid(f,p)&&corridor_clear(f,at,p.xy)))
}
pub(crate) fn permits_primary_attack(w:&World,a:ActorId,target:ActorId)->bool{
    let Some((f,at))=current(w,a).zip(from(w,a))else{return false;};
    let Some(c)=CombatFrame::current(w)else{return false;};
    if cover(f,at).is_some(){return false;}
    let Some(contact)=c.contact(a,target)else{return false;};
    if yes(&contact.in_range){return true;}
    no(&contact.in_range)&&f.approaches.get(&target).is_some_and(yes)
        &&c.hostile_xy(target).and_then(cell).is_some_and(|p|corridor_clear(f,at,p))
}

/// Only L3 holds escape attempt memory, keyed by its existing Task/revision
/// binding. Candidate attempts consume the budget even if Gateway defers.
#[derive(Clone,Debug,Default)]
pub(crate) struct Response{
    active:Option<(CellKey,Tick)>,
    retry_at:Tick,
    attempts:u8,
    tried:BTreeSet<CellKey>,
}
impl Response{
    pub(crate) fn choose(&mut self,w:&World,t:&Task<Goal>,excluded:&BTreeSet<ActorId>)->Option<ActorOutput<LocalIntent>>{
        let a=t.spec.actor;
        let Some((f,at))=current(w,a).zip(from(w,a))else{return Some(ActorOutput::Need(Need::Observation));};
        if w.graph.is_some(){return Some(ActorOutput::Need(Need::RouteSupport));}
        if let Some((_,threat,_))=cover(f,at){
            if let Some((post,until))=self.active{
                if w.tick<until&&permits_evade(w,a,post){
                    return Some(ActorOutput::Step(LocalIntent::EvadeControl{to:post}));
                }
                self.active=None;
            }
            if let Some((target,_,_))=cover(f,at){
                if !excluded.contains(&target)&&permits_counter(w,t,target){
                    return Some(ActorOutput::Step(LocalIntent::CounterControl{target}));
                }
            }
            if !yes(&f.emergency_interrupt)||self.attempts>=MAX_ESCAPES||w.tick<self.retry_at{
                return Some(ActorOutput::Need(Need::RouteSupport));
            }
            let best=f.posts.iter().filter(|(to,_)|!self.tried.contains(*to)&&escape_valid(f,at,**to))
                .filter_map(|(&to,p)|Some((escape_rank(at,threat,p.xy)?,to))).min().map(|(_,to)|to);
            let Some(post)=best else{return Some(ActorOutput::Need(Need::RouteSupport));};
            self.attempts+=1;self.tried.insert(post);self.retry_at=w.tick.saturating_add(ESCAPE_COOLDOWN);
            self.active=Some((post,w.tick.saturating_add(ESCAPE_WINDOW)));
            return Some(ActorOutput::Step(LocalIntent::EvadeControl{to:post}));
        }
        self.active=None;
        if let Goal::Attack{target,..}=&t.spec.goal{
            if excluded.contains(target){return Some(ActorOutput::Need(Need::Observation));}
            if let Some(p)=f.crush.get(target){
                if permits_crush(w,t,*target,p.cell){
                    return if f.native_move_target.known()==Some(&Some(p.cell)){Some(ActorOutput::Wait)}
                        else{Some(ActorOutput::Step(LocalIntent::Crush{target:*target,to:p.cell}))};
                }
            }
            if !permits_primary_attack(w,a,*target){return Some(ActorOutput::Need(Need::RouteSupport));}
        }
        None
    }
}
