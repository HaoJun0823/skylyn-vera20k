//! L4 turns an effective local intent into mechanism actions. Short evasions
//! do not replace L3's target/risk or L2's task. A single Gateway still owns
//! every native submission; current real SDK adapter only implements Move.
use crate::core::{ActorId, Attempt, Coordinator, Need, Task, TaskId, Tick};
use super::{combat::{CombatFrame,Risk}, l0::{distance,tactical}, world::*};
use std::collections::BTreeMap;

pub fn travel_action(actor: ActorId, intent: &LocalIntent, world: &World) -> Result<Action, Need> {
    let facts = world.actors.get(&actor).ok_or(Need::Observation)?;
    facts.position.known().ok_or(Need::Observation)?;
    let modes = facts.movement.known().ok_or(Need::Observation)?;
    match intent {
        LocalIntent::Travel { to, mode } => {
            if !modes.contains(mode) { return Err(Need::RouteSupport); }
            if *mode != Mode::Native && world.graph.is_none() { return Err(Need::RouteSupport); }
            Ok(Action::Move { to:*to, mode:*mode })
        }
        _=>Err(Need::Observation),
    }
}
const DIVERSION_INTERVAL:Tick=45;
const MAX_DIVERSION_TICKS:u32=30;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Diversion {task:TaskId,revision:u64,issued:Tick,until:Tick,post:CellKey,target:ActorId}
#[derive(Clone,Debug)]
pub(crate) struct Choice {pub action:Option<Action>,diversion:Option<Diversion>}
impl Choice {
    fn action(a:Action)->Self {Self{action:Some(a),diversion:None}}
    fn wait()->Self {Self{action:None,diversion:None}}
}
#[derive(Default)]
pub(crate) struct Executor { diversions:BTreeMap<ActorId,Diversion> }
impl Executor {
    pub fn reconcile(&mut self,l2:&Coordinator<Goal>) {
        self.diversions.retain(|_,d|l2.task(d.task).is_some_and(|t|t.state.active()&&t.revision==d.revision));
    }
    pub fn clear(&mut self) {self.diversions.clear();}
    pub fn select(&self,task:&Task<Goal>,intent:&LocalIntent,world:&World,last:Option<&Attempt<Action>>,march:bool,strict:bool,special:bool)->Result<Choice,Need> {
        let actor=task.spec.actor;
        match intent {
            LocalIntent::EvadeControl{to}=>{
                if !special||!matches!(&task.spec.goal,Goal::Reach{..}|Goal::Attack{..})
                    ||!super::special::permits_evade(world,actor,*to){return Err(Need::RouteSupport);}
                return travel_action(actor,&LocalIntent::Travel{to:*to,mode:Mode::Native},world).map(Choice::action);
            }
            LocalIntent::CounterControl{target}=>{
                if !special||!super::special::permits_counter(world,task,*target){return Err(Need::Observation);}
                return Ok(if super::micro::native_holds(world,actor,*target){Choice::wait()}
                    else{Choice::action(Action::Attack{target:*target})});
            }
            LocalIntent::Crush{target,to}=>{
                if !special||!super::special::permits_crush(world,task,*target,*to){return Err(Need::Observation);}
                return travel_action(actor,&LocalIntent::Travel{to:*to,mode:Mode::Native},world).map(Choice::action);
            }
            LocalIntent::Travel {to,mode}=>{
                if special&&(*mode!=Mode::Native||!super::special::permits_primary_move(world,actor,*to)){
                    return Err(Need::RouteSupport);
                }
                if matches!(&task.spec.goal,Goal::Reach{..})&&world.walk_safety.contains_key(&actor)
                    &&(world.graph.is_some()||!super::walk::permits_leg(world,task,*to)){
                    return Err(Need::RouteSupport);
                }
                return travel_action(actor,intent,world).map(Choice::action);
            },
            LocalIntent::Standby=>return if CombatFrame::current(world).and_then(|f|f.actors.get(&actor))
                .is_some_and(|a|a.hold_supported.known()==Some(&true)) {Ok(Choice::action(Action::Hold))} else {Ok(Choice::wait())},
            LocalIntent::CollectOre{..}|LocalIntent::DeliverOre{..}=>{
                let Goal::Harvest{refinery,max_haul}=&task.spec.goal else {return Err(Need::Observation);};
                return super::mining::execute(world,actor,*refinery,*max_haul,intent).map(Choice::action);
            }
            LocalIntent::Board{carrier}=>{
                if super::transport::choose(world,actor,&task.spec.goal)!=crate::core::ActorOutput::Step(intent.clone()){return Err(Need::Observation);}
                return Ok(Choice::action(Action::Board{carrier:*carrier}));
            }
            LocalIntent::Unload{passenger,destination}=>{
                if super::transport::choose(world,actor,&task.spec.goal)!=crate::core::ActorOutput::Step(intent.clone()){return Err(Need::Observation);}
                return Ok(Choice::action(Action::Unload{passenger:*passenger,destination:*destination}));
            }
            LocalIntent::Breach{wall}=>{
                let Goal::Breach{target}=&task.spec.goal else{return Err(Need::Observation);};
                if super::breach::choose(world,actor,*target)!=crate::core::ActorOutput::Step(intent.clone()){return Err(Need::Observation);}
                return Ok(Choice::action(Action::Breach{wall:*wall}));
            }
            LocalIntent::Pack=>return if matches!(&task.spec.goal,Goal::Pack)&&super::recovery::packable(world,actor){Ok(Choice::action(Action::Pack))}else{Err(Need::Observation)},
            LocalIntent::Capture{target}=>{
                if !matches!(&task.spec.goal,Goal::Capture{target:t} if t==target)
                    || super::capture::choose(world,actor,*target)!=crate::core::ActorOutput::Step(intent.clone()){
                    return Err(Need::Observation);
                }
                return Ok(Choice::action(Action::Capture{target:*target}));
            }
            LocalIntent::Engage{..}=>{},
        }
        let LocalIntent::Engage {target,risk,guard}=intent else {unreachable!()};
        let (target,risk,guard)=(*target,*risk,*guard);
        use super::micro::{self,Scope};
        let frame=CombatFrame::current(world).ok_or(Need::Observation)?;
        let facts=frame.actors.get(&actor).ok_or(Need::Observation)?;
        let unit=world.actors.get(&actor).ok_or(Need::Observation)?;
        unit.position.known().ok_or(Need::Observation)?;
        // Recheck the exact L2 scope, not just a compatible native contact.
        let scope=match &task.spec.goal{
            Goal::Attack{target:t,risk:r} if !guard&&*t==target&&*r==risk=>None,
            Goal::Guard{anchor:Some(anchor)} if guard&&risk==Risk::Cautious=>Some(Scope::Guard(*anchor)),
            Goal::Escort{protectee,risk:r,..} if guard&&*r==risk
                &&facts.escort_supported.known()==Some(&true)=>{
                let xy=world.actors.get(protectee).filter(|u|u.position.known().is_some())
                    .and_then(|u|u.xy).ok_or(Need::Observation)?;
                Some(Scope::Escort{protectee:*protectee,xy})
            },
            Goal::Screen{target:site} if guard&&risk==Risk::Cautious&&super::screen::ready(world,actor,*site)=>Some(Scope::Screen(*site)),
            Goal::Reach{..} if guard&&risk==Risk::Advance&&march&&micro::march_admitted(world,actor)=>Some(Scope::March),
            _=>return Err(Need::Observation),
        };
        if let Some(scope)=scope{
            if !scope.permits(unit.xy.ok_or(Need::Observation)?,target,frame.hostile_xy(target).ok_or(Need::Observation)?){
                return Err(Need::Observation);
            }
        }
        micro::permits_attack(world,actor,target,guard,strict)?;
        if special&&!super::special::permits_primary_attack(world,actor,target){return Err(Need::RouteSupport);}
        let attack=Action::Attack{target};
        let held=micro::native_holds(world,actor,target);
        let unchanged=||if held{Choice::wait()}else{Choice::action(attack.clone())};
        let last=last.filter(|a|a.task==task.id&&a.revision==task.revision);
        let diversion=self.diversions.get(&actor).filter(|d|d.task==task.id&&d.revision==task.revision&&d.target==target);
        // Restore the attack after arrival or a finite time budget. No second
        // diversion is allowed until the original Attack has been resubmitted.
        if let Some(d)=diversion {
            if last.is_some_and(|a|matches!(&a.action,Action::Move{..})) {
                if world.tick<d.until && unit.position.known()!=Some(&d.post) {return Ok(Choice::wait());}
                return Ok(unchanged());
            }
            if world.tick.saturating_sub(d.issued)<DIVERSION_INTERVAL {return Ok(unchanged());}
        }
        // A guard does not leave its local post on a tactical excursion.
        // Only start a temporary move during a real ongoing engagement.
        if guard || special || (world.micro.contains_key(&actor)&&!held)
            || (!held&&!last.is_some_and(|a|a.submitted&&a.action==attack))
            || !micro::interruption_allowed(world,actor)
            || facts.native_target.known()!=Some(&Some(target))
            || !unit.movement.known().is_some_and(|m|m.contains(&Mode::Native))
        {return Ok(unchanged());}
        let Some(here)=unit.xy else{return Ok(unchanged());};
        let (Ok(x),Ok(y))=(u16::try_from(here.0),u16::try_from(here.1)) else{return Ok(unchanged());};
        let target_xy=frame.hostile_xy(target).ok_or(Need::Observation)?;
        let post_allowed=|p:(u16,u16)| {
            facts.posts.get(&p).is_some_and(|post|p.0<facts.extent.0 && p.1<facts.extent.1
                && post.travel_ticks>0 && post.travel_ticks<=MAX_DIVERSION_TICKS
                && (risk==Risk::Cautious || (post.travel_ticks<=15
                    && distance((i32::from(p.0),i32::from(p.1)),target_xy)<=distance(here,target_xy))))
        };
        // Ported blast ranking; actual candidate travel time must fit the
        // relevant native impact window, including reaction allowance.
        let dodge=tactical::escape_cell_where((x,y),&facts.shells,facts.extent,|p| {
            if !post_allowed(p) {return false;}
            let travel=facts.posts[&p].travel_ticks.saturating_add(tactical::REACTION_FRAMES);
            let xy=(i32::from(p.0),i32::from(p.1));
            facts.shells.iter().all(|s| {
                let before=tactical::shell_exposure(here,s);
                let after=tactical::shell_exposure(xy,s);
                after<=before && (after==before || travel<=s.frames)
            })
        });
        let chosen=dodge.or_else(|| {
            // Legacy fire-and-move: only reload time is used for backing out.
            // An explicit Advance intent never kites backward.
            if risk!=Risk::Cautious || !facts.rearm.known().is_some_and(|&v|v>0) {return None;}
            let t=u16::try_from(target_xy.0).ok().zip(u16::try_from(target_xy.1).ok());
            tactical::step_out_where((x,y),&facts.threats,t,|p| {
                post_allowed(p) && facts.rearm.known().is_some_and(|&v|facts.posts[&p].travel_ticks<=v)
                    && tactical::exposure_to_all((i32::from(p.0),i32::from(p.1)),&facts.shells)
                        <=tactical::exposure_to_all(here,&facts.shells)
            })
        });
        let Some(post)=chosen.and_then(|p|facts.posts.get(&p)) else{return Ok(unchanged());};
        if unit.position.known()==Some(&post.cell) {return Ok(unchanged());}
        Ok(Choice{action:Some(Action::Move{to:post.cell,mode:Mode::Native}),
            diversion:Some(Diversion{task:task.id,revision:task.revision,issued:world.tick,
                until:world.tick.saturating_add(u64::from(post.travel_ticks)),post:post.cell,target})})
    }
    pub fn note_attempt(&mut self,actor:ActorId,choice:&Choice,accepted:bool) {
        if let Some(mut d)=choice.diversion {
            if !accepted {d.until=d.issued;}
            self.diversions.insert(actor,d);
        }
    }
}
