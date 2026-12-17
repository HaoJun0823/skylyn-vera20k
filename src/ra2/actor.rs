use super::{combat::{CombatFrame, FireSample, Risk, TargetPresence}, l0, world::*};
use crate::core::{ActorId, ActorOutput, Coordinator, Domain, Evidence, Need, Task, TaskId};
use std::collections::{BTreeMap,BTreeSet};

pub use l0::graph::{Route, route};
/// L3 is a persistent entity-associated policy, not a task implementation.
#[derive(Clone, Debug, Default)]
pub struct Actor {
    pub task: Option<TaskId>,
    pub revision: u64,
    fire_sample: Option<FireSample>,
    mining_sample: Option<super::mining::MiningSample>,
    approach: Option<((i32,i32),(i32,i32),u64)>,
    /// A short recovery post never replaces the L2 objective.
    pub recovery: Option<CellKey>,
    walk: super::walk::Motion,
    micro_required: bool,
    march: super::micro::March,
    special_response: super::special::Response,
    pub last_step: Option<LocalIntent>,
    pub need: Option<Need>,
}
impl Actor {
    fn bind(&mut self, task:&Task<Goal>) {
        if self.task != Some(task.id) || self.revision != task.revision {
            *self = Self { task:Some(task.id), revision:task.revision, ..Self::default() };
        }
    }
    fn observe_progress(&mut self, task:&Task<Goal>, world:&World)->bool {
        self.bind(task);
        if let Goal::Harvest{refinery,..}=&task.spec.goal {
            let mut next=super::mining::MiningSample::read(task.id,task.revision,world,task.spec.actor,*refinery);
            let progressed=self.mining_sample.as_ref().zip(next.as_mut()).is_some_and(|(a,b)|a.advance(b));
            self.mining_sample=next;
            return progressed;
        }
        let Goal::Attack {target,..}=&task.spec.goal else {return false;};
        self.micro_required|=world.micro.contains_key(&task.spec.actor);
        if self.micro_required&&super::micro::permits_attack(world,task.spec.actor,*target,false,true).is_err(){
            self.fire_sample=None;self.approach=None;return false;
        }
        let frame=CombatFrame::current(world).filter(|f|f.contact(task.spec.actor,*target)
            .is_some_and(|c|c.compatible.known()==Some(&true)));
        let next=if !self.micro_required||super::micro::native_holds(world,task.spec.actor,*target){
            frame.and_then(|f| f.actors.get(&task.spec.actor))
                .and_then(|f| FireSample::read(task.id,task.revision,world.tick,*target,f))
        }else{None};
        let fired=self.fire_sample.as_ref().zip(next.as_ref()).is_some_and(|(a,b)|a.progressed(b));
        self.fire_sample=next;
        // A moving enemy is not evidence that this Actor moved. Reset the
        // approach baseline when the target changes position; require a new
        // best distance for a fixed observed target position.
        let pair=world.actors.get(&task.spec.actor).filter(|a|a.position.known().is_some()).and_then(|a|a.xy)
            .zip(frame.and_then(|f|f.hostile_xy(*target)));
        let approached=if let Some((pos,dest))=pair {
            let d=l0::distance(pos,dest);
            let progress=self.approach.is_some_and(|(old,goal,best)|goal==dest && old!=pos && d<best);
            let best=self.approach.filter(|(_,goal,_)|*goal==dest).map_or(d,|(_,_,best)|best.min(d));
            self.approach=Some((pos,dest,best));
            progress
        } else { self.approach=None; false };
        fired || approached
    }
    pub fn step(&mut self, task: &Task<Goal>, world: &World) -> ActorOutput<LocalIntent> {
        self.step_scoped(task,world,false,false,false,&BTreeSet::new())
    }
    fn step_scoped(&mut self,task:&Task<Goal>,world:&World,march:bool,strict:bool,special:bool,excluded:&BTreeSet<ActorId>)
        ->ActorOutput<LocalIntent>{
        use super::micro::{self,Scope};
        self.bind(task);
        let actor=task.spec.actor;
        self.micro_required|=strict||world.micro.contains_key(&actor);
        let required=self.micro_required;
        let emergency=if special{self.special_response.choose(world,task,excluded)}else{None};
        let result=if let Some(reply)=emergency{reply}else{match &task.spec.goal {
            Goal::Reach {cell,..}=>{
                let route_priority=self.walk.applies(world,task)||self.recovery.is_some()
                    ||world.ground_projections.get(&actor).is_some_and(|p|p.observed_at==world.tick&&p.native_walk_stalled);
                if march&&!route_priority&&world.actors.get(&actor).and_then(|a|a.position.known())!=Some(cell){
                    match self.march.choose(world,actor,excluded){
                        Ok(Some(target))=>ActorOutput::Step(LocalIntent::Engage{target,risk:Risk::Advance,guard:true}),
                        Ok(None)=>self.travel(task,world,*cell),
                        Err(n)=>ActorOutput::Need(n),
                    }
                }else{self.travel(task,world,*cell)}
            },
            Goal::Attack {target,risk}=>{
                if excluded.contains(target){ActorOutput::Need(Need::Observation)}
                else{match micro::permits_attack(world,actor,*target,false,required){
                    Ok(())=>ActorOutput::Step(LocalIntent::Engage{target:*target,risk:*risk,guard:false}),
                    Err(n)=>ActorOutput::Need(n),
                }}
            }
            Goal::Guard {anchor}=>{
                let chosen=match anchor{
                    Some(anchor)=>micro::local(world,actor,Scope::Guard(*anchor),required,excluded),
                    None=>Ok(None),
                };
                match chosen{
                    Ok(Some(target))=>ActorOutput::Step(LocalIntent::Engage{target,risk:Risk::Cautious,guard:true}),
                    Err(n) if required=>ActorOutput::Need(n),
                    _ if CombatFrame::current(world).and_then(|f|f.actors.get(&actor))
                        .is_some_and(|a|a.hold_supported.known()==Some(&true))=>ActorOutput::Step(LocalIntent::Standby),
                    _=>ActorOutput::Wait,
                }
            }
            Goal::Escort {protectee,xy,risk,..}=>self.escort(task,world,*protectee,*xy,*risk,required,excluded),
            Goal::Harvest{refinery,max_haul}=>super::mining::choose(world,task.spec.actor,*refinery,*max_haul),
            Goal::Ride{..}|Goal::Carry{..}=>super::transport::choose(world,task.spec.actor,&task.spec.goal),
            Goal::Screen{target}=>super::screen::choose_scoped(world,actor,*target,required,excluded),
            Goal::Breach{target}=>super::breach::choose(world,task.spec.actor,*target),
            Goal::Pack=>if super::recovery::packable(world,task.spec.actor){ActorOutput::Step(LocalIntent::Pack)}else{ActorOutput::Need(Need::Observation)},
            Goal::Capture{target}=>super::capture::choose(world,task.spec.actor,*target),
            Goal::Launch {..}|Goal::Produce {..}=>ActorOutput::Wait,
        }};
        match &result {
            ActorOutput::Step(a)=>{self.last_step=Some(a.clone());self.need=None;}
            ActorOutput::Need(n)=>self.need=Some(n.clone()),
            ActorOutput::Wait=>self.need=None,
        }
        result
    }
    fn escort(&self,task:&Task<Goal>,world:&World,protectee:ActorId,goal_xy:(i32,i32),risk:Risk,required:bool,excluded:&BTreeSet<ActorId>)->ActorOutput<LocalIntent> {
        let result=(|| {
            let frame=CombatFrame::current(world)?;
            let actor=task.spec.actor;
            let own=world.actors.get(&actor)?;
            let protected=world.actors.get(&protectee)?;
            own.position.known()?; protected.position.known()?;
            let pos=own.xy?; let protected_xy=protected.xy?;
            let combat=frame.actors.get(&actor)?;
            if combat.escort_supported.known()!=Some(&true) {return Some(ActorOutput::Need(Need::Observation));}
            // Legacy follow distance, with no strategic permission to change
            // the protectee's mission or recruit another actor.
            if l0::distance(pos,protected_xy)>4 {
                let projection=world.ground_projections.get(&actor).filter(|p|p.observed_at==world.tick)?;
                let from=(u16::try_from(protected_xy.0).ok()?,u16::try_from(protected_xy.1).ok()?);
                let dest=(u16::try_from(goal_xy.0).ok()?,u16::try_from(goal_xy.1).ok()?);
                let post=l0::escort::follow_post(from,dest,|p|projection.posts.contains_key(&p)
                    && p.0<projection.extent.0 && p.1<projection.extent.1)
                    .or_else(|| {
                        // The protected actor may already be at the goal.
                        // Choose a verified nearby post, not its occupied cell.
                        projection.posts.keys().copied().filter(|p|*p!=from
                            && p.0<projection.extent.0 && p.1<projection.extent.1
                            && l0::distance((i32::from(p.0),i32::from(p.1)),protected_xy)<=4)
                            .min_by_key(|p|(l0::distance(pos,(i32::from(p.0),i32::from(p.1))),*p))
                    });
                let Some(to)=post.and_then(|p|projection.posts.get(&p)).copied() else {
                    return Some(ActorOutput::Need(Need::RouteSupport));
                };
                if !own.movement.known()?.contains(&Mode::Native) {return Some(ActorOutput::Need(Need::RouteSupport));}
                if own.position.known()==Some(&to) {return Some(ActorOutput::Need(Need::RouteSupport));}
                return Some(ActorOutput::Step(LocalIntent::Travel{to,mode:Mode::Native}));
            }
            let target=super::micro::local(world,actor,super::micro::Scope::Escort{protectee,xy:protected_xy},required,excluded);
            Some(match target {
                Ok(Some(target))=>ActorOutput::Step(LocalIntent::Engage{target,risk,guard:true}),
                Err(n) if required=>ActorOutput::Need(n),
                _ if combat.hold_supported.known()==Some(&true)=>ActorOutput::Step(LocalIntent::Standby),
                _=>ActorOutput::Wait,
            })
        })();
        result.unwrap_or(ActorOutput::Need(Need::Observation))
    }
    fn travel(&mut self,task:&Task<Goal>,world:&World,target:CellKey)->ActorOutput<LocalIntent> {
        let cell=&target;
        let result = (|| {
            let unit = world.actors.get(&task.spec.actor)?;
            let at = *unit.position.known()?;
            if at == *cell {
                return Some(ActorOutput::Wait);
            }
            let modes = unit.movement.known()?;
            if let Some(choice)=self.walk.choose(world,task){return Some(choice);}
            if let Some(graph) = &world.graph {
                match route(graph, at, *cell, modes).and_then(|r| r.steps.first().copied()) {
                    Some(e) => Some(ActorOutput::Step(LocalIntent::Travel {
                        to: e.to,
                        mode: e.mode,
                    })),
                    None => Some(ActorOutput::Need(Need::RouteSupport)),
                }
            } else if modes.contains(&Mode::Native) {
                // Only a matching verified projection may authorize this
                // local method. No projection means use ordinary native Move.
                let projection = world.ground_projections.get(&task.spec.actor)
                    .filter(|p| p.observed_at == world.tick);
                if self.recovery == Some(at) { self.recovery = None; }
                if let Some(post) = self.recovery {
                    if projection.is_some_and(|p| p.posts.values().any(|&v| v == post)) {
                        return Some(ActorOutput::Step(LocalIntent::Travel { to: post, mode: Mode::Native }));
                    }
                    self.recovery = None;
                }
                // The original move has had an opportunity to progress.
                // This is a bounded recovery attempt, not a new strategic task.
                if self.last_step.is_some()
                    && projection.is_some_and(|p| p.native_walk_stalled)
                    && world.tick.saturating_sub(task.last_progress) >= 45 {
                    if let (Some(p), Some((sx,sy))) = (projection, unit.xy) {
                        let Goal::Reach { xy:(gx,gy), .. } = &task.spec.goal else { unreachable!() };
                        if let (Ok(sx),Ok(sy),Ok(gx),Ok(gy)) =
                            (u16::try_from(sx),u16::try_from(sy),u16::try_from(*gx),u16::try_from(*gy))
                        {
                            if l0::distance((i32::from(sx),i32::from(sy)),(i32::from(gx),i32::from(gy))) >= 5 {
                                if let Ok(path) = l0::navigation::ground_route(p.extent,(sx,sy),(gx,gy),
                                    |cell| p.posts.contains_key(&cell) || cell == (sx,sy)) {
                                    if let Some(post) = l0::navigation::next_post(&path)
                                        .filter(|&(x,y)| x.abs_diff(sx).max(y.abs_diff(sy)) >= 2)
                                        .and_then(|q| p.posts.get(&q)).copied()
                                        .filter(|&q| q != *cell && q != at) {
                                        self.recovery = Some(post);
                                        return Some(ActorOutput::Step(LocalIntent::Travel { to: post, mode: Mode::Native }));
                                    }
                                }
                            }
                        }
                    }
                }
                Some(ActorOutput::Step(LocalIntent::Travel {
                    to: *cell,
                    mode: Mode::Native,
                }))
            } else {
                Some(ActorOutput::Need(Need::RouteSupport))
            }
        })()
        .unwrap_or(ActorOutput::Need(Need::Observation));
        result
    }
}
/// Task effect/progress interpretation; only observation can satisfy Reach.
/// A successful SDK return is deliberately not an input to this function.
pub fn observe_goal(task: &Task<Goal>, world: &World) -> Evidence {
    match &task.spec.goal {
        Goal::Guard {..}=>return if world.actors.get(&task.spec.actor).is_some_and(|a|a.position.known().is_some()) {
            Evidence::Maintaining
        } else {Evidence::Unknown},
        Goal::Attack {target,..}=>return match CombatFrame::current(world).and_then(|f|f.targets.get(target)) {
            Some(TargetPresence::Destroyed)=>Evidence::Satisfied,
            Some(TargetPresence::NonHostile)=>Evidence::Impossible,
            Some(TargetPresence::Hostile{..})=>Evidence::Pending,
            None=>Evidence::Unknown,
        },
        Goal::Escort {protectee,destination,xy,..}=> {
            let Some((own,protected))=world.actors.get(&task.spec.actor).zip(world.actors.get(protectee)) else {return Evidence::Unknown;};
            let Some((a,b))=own.position.known().zip(protected.position.known()) else {return Evidence::Unknown;};
            let Some((a_xy,b_xy))=own.xy.zip(protected.xy) else {return Evidence::Unknown;};
            let gap=l0::distance(a_xy,b_xy);
            if *b==*destination && gap<=4 {return Evidence::Satisfied;}
            let _=a; // current guard position is also required, not inferred.
            return Evidence::Remaining(l0::distance(b_xy,*xy).saturating_add(gap.saturating_sub(4)).max(1));
        }
        Goal::Harvest{refinery,..}=>return if super::mining::eligible(world,task.spec.actor,*refinery)
            && world.actors.get(&task.spec.actor).is_some_and(|f|f.position.known().is_some()) {
            Evidence::Pending
        } else {Evidence::Unknown},
        Goal::Ride{..}|Goal::Carry{..}=>return super::transport::evidence(world,task.spec.actor,&task.spec.goal),
        Goal::Screen{target}=>return super::screen::evidence(world,task.spec.actor,*target),
        Goal::Breach{target}=>return super::breach::evidence(world,*target),
        Goal::Pack=>return Evidence::Pending,
        Goal::Capture{target}=>return super::capture::evidence(world,*target),
        Goal::Launch {..}|Goal::Produce {..}=>return Evidence::Unknown,
        Goal::Reach {..}=>{},
    }
    let Some(unit) = world.actors.get(&task.spec.actor) else {
        return Evidence::Unknown;
    };
    let Some(&at) = unit.position.known() else {
        return Evidence::Unknown;
    };
    let Goal::Reach { cell, xy } = &task.spec.goal else { return Evidence::Unknown; };
    if at == *cell {
        return Evidence::Satisfied;
    }
    if let Some(graph) = &world.graph {
        return unit
            .movement
            .known()
            .and_then(|m| route(graph, at, *cell, m))
            .map(|r| Evidence::Remaining(r.cost))
            .unwrap_or(Evidence::Unknown);
    }
    unit.xy
        .map(|p| Evidence::Remaining(l0::distance(p, *xy).max(1)))
        .unwrap_or(Evidence::Unknown)
}
/// Entity-local memory is distinct from L2's task ledger.
#[derive(Default)]
pub struct ActorBank {
    entities: BTreeMap<ActorId, Actor>,
}
impl ActorBank {
    pub fn get(&self, id: ActorId) -> Option<&Actor> {
        self.entities.get(&id)
    }
    pub(crate) fn requires_micro(&self,task:&Task<Goal>)->bool{
        self.entities.get(&task.spec.actor).is_some_and(|a|a.task==Some(task.id)
            &&a.revision==task.revision&&a.micro_required)
    }
    pub fn observed_progress(&mut self, task:&Task<Goal>, world:&World)->bool {
        self.observed_progress_scoped(task,world,false)
    }
    pub(crate) fn observed_progress_scoped(&mut self,task:&Task<Goal>,world:&World,strict:bool)->bool{
        let a=self.entities.entry(task.spec.actor).or_default();
        a.bind(task);a.micro_required|=strict;a.observe_progress(task,world)
    }
    pub fn step(&mut self, task: &Task<Goal>, world: &World) -> ActorOutput<LocalIntent> {
        self.step_scoped(task,world,false,false,false,&BTreeSet::new())
    }
    pub(crate) fn step_scoped(&mut self,task:&Task<Goal>,world:&World,march:bool,strict:bool,special:bool,excluded:&BTreeSet<ActorId>)
        ->ActorOutput<LocalIntent>{
        self.entities.entry(task.spec.actor).or_default().step_scoped(task,world,march,strict,special,excluded)
    }
    /// Exact verified return; even at home, issue Move if a native attack
    /// is still active. No local alternate post or opportunistic attack.
    pub(crate) fn step_shield_return(&mut self,t:&Task<Goal>,w:&World,key:super::shield_ops::Key,
        cell:CellKey,xy:(i32,i32))->ActorOutput<LocalIntent>{
        let a=self.entities.entry(t.spec.actor).or_default();a.bind(t);
        let home=u16::try_from(xy.0).ok().zip(u16::try_from(xy.1).ok())
            .map(|xy|super::shield_ops::Home{cell,xy});
        let result=if home.is_some_and(|h|super::shield_ops::retreat_admitted(w,key,t.spec.actor,h)){
            ActorOutput::Step(LocalIntent::Travel{to:cell,mode:Mode::Native})
        }else{ActorOutput::Need(Need::RouteSupport)};
        match &result{
            ActorOutput::Step(i)=>{a.last_step=Some(i.clone());a.need=None;},
            ActorOutput::Need(n)=>a.need=Some(n.clone()),ActorOutput::Wait=>a.need=None,
        }
        result
    }
    pub fn reconcile(&mut self, world: &World) {
        // A missing position is not a death certificate. Keep entity-local
        // state while its grant remains valid; adapter owns actual identity.
        self.entities
            .retain(|id, _| world.authority.permits(*id, Domain::Forces));
    }

    pub fn release_inactive(&mut self, l2: &Coordinator<Goal>) {
        for actor in self.entities.values_mut() {
            if actor
                .task
                .is_some_and(|id| l2.task(id).is_none_or(|t| !t.state.active() || t.revision!=actor.revision))
            {
                *actor=Actor::default();
            }
        }
    }
}
