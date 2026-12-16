use super::{
    actor::{ActorBank, observe_goal},
    l0,
    world::*,
};
use crate::core::*;

/// L1 intent: goal and optional eligible population, never a forced route.
/// The probe's intent comes from the player; a native strategy or LLM can
/// later produce the same typed objective.
#[derive(Clone, Debug)]
pub struct Intent {
    pub goal: Goal,
    pub candidates: Vec<ActorId>,
    pub deadline: Tick,
    pub no_progress_limit: Tick,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    NoCandidate,
    Assign(AssignError),
}

pub struct Controller {
    pub l2: Coordinator<Goal>,
    pub actors: ActorBank,
    gateway: Gateway<Action>,
    last_tick: Option<Tick>,
}
impl Default for Controller {
    fn default() -> Self {
        Self {
            l2: Coordinator::default(),
            actors: ActorBank::default(),
            gateway: Gateway::new(15),
            last_tick: None,
        }
    }
}
impl Controller {
    /// L2 chooses a feasible reservation from L0's ranked population.
    /// A domain plan may instead reserve multiple independent actors in one
    /// `assign_batch`; it must never create a synthetic composite actor.
    pub fn plan(&mut self, intent: Intent, world: &World) -> Result<TaskId, PlanError> {
        for c in l0::movement_candidates(world, &intent.goal, &intent.candidates) {
            let spec = TaskSpec {
                actor: c.actor,
                domain: Domain::Forces,
                goal: intent.goal.clone(),
                claims: vec![],
                deadline: intent.deadline,
                no_progress_limit: intent.no_progress_limit,
            };
            match self.l2.assign(spec, &world.authority, world.tick) {
                Ok(id) => return Ok(id),
                Err(AssignError::Conflict(_)) => continue,
                Err(e) => return Err(PlanError::Assign(e)),
            }
        }
        Err(PlanError::NoCandidate)
    }
    pub fn cancel_all(&mut self) {
        for id in self.l2.active_ids() {
            self.l2.cancel(id);
        }
    }
    pub fn last_attempt(&self, id: ActorId) -> Option<&Attempt<Action>> {
        self.gateway.last(id)
    }
    /// The only call chain that reaches L4/host submission.
    /// A render duplicate may revoke authority but cannot emit another order.
    pub fn update(
        &mut self,
        world: &World,
        sink: &mut impl CommandSink<Action>,
        max_attempts: usize,
    ) {
        self.l2.reconcile_authority(&world.authority, world.tick);
        if self.last_tick.is_some_and(|t| world.tick < t) {
            self.cancel_all();
            return;
        }
        self.actors.reconcile(world);
        self.actors.release_inactive(&self.l2);
        if self.last_tick == Some(world.tick) {
            return;
        }
        self.last_tick = Some(world.tick);
        let mut remaining = max_attempts;
        for id in self.l2.active_ids() {
            let task = self.l2.task(id).expect("active task").clone();
            self.l2.observe(id, observe_goal(&task, world), world.tick);
            if self.l2.task(id).is_none_or(|t| t.state.terminal()) {
                continue;
            }
            match self.actors.step(&task, world) {
                ActorOutput::Need(_) => self.l2.blocked(id),
                ActorOutput::Wait => {}
                ActorOutput::Step(action) => {
                    if remaining == 0 {
                        continue;
                    }
                    let p = Proposal {
                        task: id,
                        actor: task.spec.actor,
                        domain: task.spec.domain,
                        action,
                    };
                    match self
                        .gateway
                        .submit(&self.l2, &world.authority, world.tick, p, sink)
                    {
                        Submit::Submitted => {
                            remaining -= 1;
                        }
                        Submit::Rejected => {
                            remaining -= 1;
                            self.l2.blocked(id);
                        }
                        Submit::Denied => self.l2.blocked(id),
                        Submit::Duplicate => {
                            if self
                                .gateway
                                .last(task.spec.actor)
                                .is_some_and(|a| !a.submitted)
                            {
                                self.l2.blocked(id);
                            }
                        }
                        Submit::Deferred => {}
                    }
                }
            }
        }
        self.actors.release_inactive(&self.l2);
    }
}
