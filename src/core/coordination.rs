use super::model::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub struct TaskSpec<G> {
    pub actor: ActorId,
    pub domain: Domain,
    pub goal: G,
    pub claims: Vec<Resource>,
    pub deadline: Tick,
    pub no_progress_limit: Tick,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskState {
    Assigned,
    Running,
    Blocked,
    Satisfied,
    Failed,
    Unconfirmed,
    Cancelled,
}
impl TaskState {
    pub fn terminal(self) -> bool {
        matches!(
            self,
            Self::Satisfied | Self::Failed | Self::Unconfirmed | Self::Cancelled
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    EffectObserved,
    Deadline,
    NoProgress,
    Impossible,
    AuthorityLost,
    Cancelled,
}
/// Produced by domain observation, not by the command writer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    Satisfied,
    Remaining(u64),
    Impossible,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Task<G> {
    pub id: TaskId,
    pub spec: TaskSpec<G>,
    pub grant_epoch: u64,
    pub state: TaskState,
    pub end: Option<EndReason>,
    pub assigned_at: Tick,
    pub last_progress: Tick,
    pub best_remaining: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssignError {
    Unauthorized,
    Conflict(Resource),
    InvalidDeadline,
    InvalidClaim,
    IdExhausted,
}

/// L2 is the sole writer of global tasks and resource ownership.
/// This first slice reserves whole Actors; per-channel resource policies
/// and shared read access can be added when a concrete game requires them.
pub struct Coordinator<G> {
    next_id: u64,
    tasks: BTreeMap<TaskId, Task<G>>,
    leases: BTreeMap<Resource, TaskId>,
}
impl<G> Default for Coordinator<G> {
    fn default() -> Self {
        Self {
            next_id: 1,
            tasks: BTreeMap::new(),
            leases: BTreeMap::new(),
        }
    }
}
impl<G> Coordinator<G> {
    pub fn task(&self, id: TaskId) -> Option<&Task<G>> {
        self.tasks.get(&id)
    }
    pub fn active_ids(&self) -> Vec<TaskId> {
        self.tasks
            .values()
            .filter(|t| !t.state.terminal())
            .map(|t| t.id)
            .collect()
    }
    pub fn holder(&self, resource: &Resource) -> Option<TaskId> {
        self.leases.get(resource).copied()
    }
    pub fn assign(
        &mut self,
        spec: TaskSpec<G>,
        auth: &Authority,
        now: Tick,
    ) -> Result<TaskId, AssignError> {
        self.assign_batch(vec![spec], auth, now).map(|ids| ids[0])
    }
    /// All-or-none reservation in L2's local state; not an atomic native order.
    pub fn assign_batch(
        &mut self,
        mut specs: Vec<TaskSpec<G>>,
        auth: &Authority,
        now: Tick,
    ) -> Result<Vec<TaskId>, AssignError> {
        let mut pending = BTreeSet::new();
        for s in &mut specs {
            if s.deadline <= now || s.no_progress_limit == 0 {
                return Err(AssignError::InvalidDeadline);
            }
            if !auth.permits(s.actor, s.domain) {
                return Err(AssignError::Unauthorized);
            }
            s.claims.push(Resource::Actor(s.actor));
            s.claims.sort();
            s.claims.dedup();
            for r in &s.claims {
                if matches!(r, Resource::Actor(id) if *id != s.actor) {
                    return Err(AssignError::InvalidClaim);
                }
                if self.leases.contains_key(r) || !pending.insert(r.clone()) {
                    return Err(AssignError::Conflict(r.clone()));
                }
            }
        }
        let count = u64::try_from(specs.len()).map_err(|_| AssignError::IdExhausted)?;
        let next = self
            .next_id
            .checked_add(count)
            .ok_or(AssignError::IdExhausted)?;
        let mut ids = Vec::with_capacity(specs.len());
        for (offset, spec) in specs.into_iter().enumerate() {
            let id = TaskId(self.next_id + offset as u64);
            for r in &spec.claims {
                self.leases.insert(r.clone(), id);
            }
            self.tasks.insert(
                id,
                Task {
                    id,
                    spec,
                    grant_epoch: auth.epoch,
                    state: TaskState::Assigned,
                    end: None,
                    assigned_at: now,
                    last_progress: now,
                    best_remaining: None,
                },
            );
            ids.push(id);
        }
        self.next_id = next;
        Ok(ids)
    }
    pub fn permits(
        &self,
        id: TaskId,
        actor: ActorId,
        domain: Domain,
        auth: &Authority,
        now: Tick,
    ) -> bool {
        self.tasks.get(&id).is_some_and(|t| {
            !t.state.terminal()
                && t.spec.actor == actor
                && t.spec.domain == domain
                && t.grant_epoch == auth.epoch
                && auth.permits(actor, domain)
                && now < t.spec.deadline
                && t.spec.claims.iter().all(|r| self.holder(r) == Some(id))
        })
    }
    pub fn reconcile_authority(&mut self, auth: &Authority, now: Tick) {
        for id in self.active_ids() {
            let t = &self.tasks[&id];
            if t.grant_epoch != auth.epoch || !auth.permits(t.spec.actor, t.spec.domain) {
                self.finish(id, TaskState::Cancelled, EndReason::AuthorityLost);
            } else if now >= t.spec.deadline {
                self.finish(id, TaskState::Unconfirmed, EndReason::Deadline);
            }
        }
    }
    pub fn observe(&mut self, id: TaskId, evidence: Evidence, now: Tick) {
        let Some(t) = self.tasks.get_mut(&id) else {
            return;
        };
        if t.state.terminal() || now < t.assigned_at {
            return;
        }
        if now >= t.spec.deadline {
            self.finish(id, TaskState::Unconfirmed, EndReason::Deadline);
            return;
        }
        match evidence {
            Evidence::Satisfied => {
                self.finish(id, TaskState::Satisfied, EndReason::EffectObserved);
                return;
            }
            Evidence::Impossible => {
                self.finish(id, TaskState::Failed, EndReason::Impossible);
                return;
            }
            Evidence::Remaining(r) => match t.best_remaining {
                None => {
                    t.best_remaining = Some(r);
                }
                Some(best) if r < best => {
                    t.best_remaining = Some(r);
                    t.last_progress = now;
                    t.state = TaskState::Running;
                }
                _ => {}
            },
            Evidence::Unknown => {
                t.state = TaskState::Blocked;
            }
        }
        if now.saturating_sub(t.last_progress) >= t.spec.no_progress_limit {
            self.finish(id, TaskState::Unconfirmed, EndReason::NoProgress);
        }
    }
    pub fn blocked(&mut self, id: TaskId) {
        if let Some(t) = self.tasks.get_mut(&id) {
            if !t.state.terminal() {
                t.state = TaskState::Blocked;
            }
        }
    }
    pub fn cancel(&mut self, id: TaskId) {
        self.finish(id, TaskState::Cancelled, EndReason::Cancelled);
    }
    fn finish(&mut self, id: TaskId, state: TaskState, why: EndReason) {
        let Some(t) = self.tasks.get_mut(&id) else {
            return;
        };
        if t.state.terminal() {
            return;
        }
        t.state = state;
        t.end = Some(why);
        for r in &t.spec.claims {
            // A delayed release can never delete a later owner's lease.
            if self.leases.get(r) == Some(&id) {
                self.leases.remove(r);
            }
        }
    }
}
