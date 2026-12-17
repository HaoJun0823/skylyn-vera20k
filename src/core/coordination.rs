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
    Paused,
    Satisfied,
    Cancelled,
}
impl TaskState {
    pub fn active(self) -> bool {
        matches!(self, Self::Assigned | Self::Running | Self::Blocked)
    }
    pub fn terminal(self) -> bool {
        matches!(self, Self::Satisfied | Self::Cancelled)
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
    Reassigned,
}
/// Observed effects, not command acknowledgements. Progress is an observed
/// task-related activity (not proof of completion or causal credit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    Satisfied,
    Remaining(u64),
    Progress,
    /// Ongoing duty such as standard guard; no finite success condition.
    Maintaining,
    /// Task remains in progress, without evidence of new progress.
    Pending,
    Impossible,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Task<G> {
    pub id: TaskId,
    pub spec: TaskSpec<G>,
    pub grant_epoch: u64,
    /// A new revision on explicit resume invalidates old execution proposals.
    pub revision: u64,
    pub state: TaskState,
    pub end: Option<EndReason>,
    pub assigned_at: Tick,
    pub resumed_at: Tick,
    pub observed_at: Tick,
    pub last_progress: Tick,
    /// Historical best; retained over pause/resume.
    pub best_remaining: Option<u64>,
    /// Best within the current attempt. A new attempt may start elsewhere.
    attempt_best_remaining: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssignError {
    Unauthorized,
    Conflict(Resource),
    InvalidDeadline,
    InvalidClaim,
    IdExhausted,
    NotPaused,
    InvalidReplacement,
}

/// Sole writer of task lifecycle and active resource leases. Paused tasks
/// retain identity and observed progress but no longer command their actor.
/// Domain-level in-flight effects (e.g. a production line) can require longer
/// quarantine in addition to these active leases.
pub struct Coordinator<G> {
    next_id: u64,
    tasks: BTreeMap<TaskId, Task<G>>,
    leases: BTreeMap<Resource, TaskId>,
}
impl<G> Default for Coordinator<G> {
    fn default() -> Self {
        Self { next_id: 1, tasks: BTreeMap::new(), leases: BTreeMap::new() }
    }
}
impl<G> Coordinator<G> {
    pub fn task(&self, id: TaskId) -> Option<&Task<G>> { self.tasks.get(&id) }
    pub fn prune_finished(&mut self,now:Tick){
 self.tasks.retain(|_,t|!t.state.terminal()||now.saturating_sub(t.observed_at)<900);
 }
 pub fn active_ids(&self) -> Vec<TaskId> {
        self.tasks.values().filter(|t| t.state.active()).map(|t| t.id).collect()
    }
    pub fn open_ids(&self) -> Vec<TaskId> {
        self.tasks.values().filter(|t| !t.state.terminal()).map(|t| t.id).collect()
    }
    pub fn holder(&self, resource: &Resource) -> Option<TaskId> { self.leases.get(resource).copied() }
    pub fn assign(&mut self, spec: TaskSpec<G>, auth: &Authority, now: Tick) -> Result<TaskId, AssignError> {
        self.assign_batch(vec![spec], auth, now).map(|ids| ids[0])
    }
    pub fn assign_batch(&mut self, specs: Vec<TaskSpec<G>>, auth: &Authority, now: Tick) -> Result<Vec<TaskId>, AssignError> {
        self.assign_replacing(specs, &BTreeSet::new(), auth, now)
    }
    /// Explicit L2 replacement, e.g. a default guard by a requested task.
    /// Validate the entire reservation before releasing anything.
    pub fn assign_replacing(&mut self, mut specs: Vec<TaskSpec<G>>, replace: &BTreeSet<TaskId>,
        auth: &Authority, now: Tick) -> Result<Vec<TaskId>, AssignError>
    {
        let actors: BTreeSet<_> = specs.iter().map(|s| s.actor).collect();
        self.validate_replacements(replace, &actors)?;
        let mut pending = BTreeSet::new();
        for s in &mut specs {
            if s.deadline <= now || s.no_progress_limit == 0 { return Err(AssignError::InvalidDeadline); }
            if !auth.permits(s.actor, s.domain) { return Err(AssignError::Unauthorized); }
            s.claims.push(Resource::Actor(s.actor));
            s.claims.sort(); s.claims.dedup();
            for r in &s.claims {
                if matches!(r, Resource::Actor(id) if *id != s.actor) { return Err(AssignError::InvalidClaim); }
                if self.holder(r).is_some_and(|id| !replace.contains(&id)) || !pending.insert(r.clone()) {
                    return Err(AssignError::Conflict(r.clone()));
                }
            }
        }
        let count = u64::try_from(specs.len()).map_err(|_| AssignError::IdExhausted)?;
        let next = self.next_id.checked_add(count).ok_or(AssignError::IdExhausted)?;
        self.retire_replacements(replace);
        let mut ids = Vec::with_capacity(specs.len());
        for (offset, spec) in specs.into_iter().enumerate() {
            let id = TaskId(self.next_id + offset as u64);
            for r in &spec.claims { self.leases.insert(r.clone(), id); }
            self.tasks.insert(id, Task { id, spec, grant_epoch: auth.epoch, revision: 1,
                state: TaskState::Assigned, end: None, assigned_at: now, resumed_at: now,
                observed_at: now, last_progress: now, best_remaining: None, attempt_best_remaining: None });
            ids.push(id);
        }
        self.next_id = next;
        Ok(ids)
    }
    fn validate_replacements(&self, replace: &BTreeSet<TaskId>, actors: &BTreeSet<ActorId>) -> Result<(), AssignError> {
        for id in replace {
            if !self.task(*id).is_some_and(|t| t.state.active() && actors.contains(&t.spec.actor)
                && self.holder(&Resource::Actor(t.spec.actor)) == Some(*id)) {
                return Err(AssignError::InvalidReplacement);
            }
        }
        Ok(())
    }
    fn retire_replacements(&mut self, replace: &BTreeSet<TaskId>) {
        for id in replace { self.finish(*id, TaskState::Cancelled, EndReason::Reassigned); }
    }
    /// An explicit renewed L1 time budget, same task and actor, same grant.
    /// A revoked task is cancelled and cannot regain command rights.
    pub fn resume(&mut self, id: TaskId, deadline: Tick, replace: &BTreeSet<TaskId>,
        auth: &Authority, now: Tick) -> Result<u64, AssignError>
    {
        let t = self.task(id).ok_or(AssignError::NotPaused)?;
        if t.state != TaskState::Paused { return Err(AssignError::NotPaused); }
        if t.grant_epoch != auth.epoch || !auth.permits(t.spec.actor, t.spec.domain) { return Err(AssignError::Unauthorized); }
        if deadline <= now || now < t.observed_at { return Err(AssignError::InvalidDeadline); }
        self.validate_replacements(replace, &BTreeSet::from([t.spec.actor]))?;
        for r in &t.spec.claims {
            if self.holder(r).is_some_and(|holder| !replace.contains(&holder)) { return Err(AssignError::Conflict(r.clone())); }
        }
        let revision = t.revision.checked_add(1).ok_or(AssignError::IdExhausted)?;
        self.retire_replacements(replace);
        let t = self.tasks.get_mut(&id).expect("checked task");
        for r in &t.spec.claims { self.leases.insert(r.clone(), id); }
        t.revision = revision;
        t.spec.deadline = deadline;
        t.state = TaskState::Assigned;
        t.end = None;
        t.resumed_at = now;
        t.observed_at = now;
        t.last_progress = now;
        t.attempt_best_remaining = None;
        Ok(revision)
    }
    pub fn permits(&self, id: TaskId, actor: ActorId, domain: Domain, auth: &Authority, now: Tick) -> bool {
        self.tasks.get(&id).is_some_and(|t| t.state.active() && t.spec.actor == actor && t.spec.domain == domain
            && t.grant_epoch == auth.epoch && auth.permits(actor, domain)
            && now >= t.resumed_at && now >= t.observed_at && now < t.spec.deadline
            && t.spec.claims.iter().all(|r| self.holder(r) == Some(id)))
    }
    pub fn permits_revision(&self, id: TaskId, revision: u64, actor: ActorId, domain: Domain,
        auth: &Authority, now: Tick) -> bool {
        self.permits(id, actor, domain, auth, now) && self.task(id).is_some_and(|t| t.revision == revision)
    }
    pub fn reconcile_authority(&mut self, auth: &Authority, now: Tick) {
        for id in self.open_ids() {
            let t = &self.tasks[&id];
            if t.grant_epoch != auth.epoch || !auth.permits(t.spec.actor, t.spec.domain) {
                self.finish(id, TaskState::Cancelled, EndReason::AuthorityLost);
            } else if t.state.active() && now >= t.spec.deadline {
                self.pause(id, EndReason::Deadline);
            }
        }
    }
    /// Only current domain observation should call this convenience method.
    /// Delayed work must supply its original revision via observe_revision.
    pub fn observe(&mut self, id: TaskId, evidence: Evidence, now: Tick) {
        if let Some(t) = self.task(id) { self.observe_revision(id, t.revision, evidence, now); }
    }
    pub fn observe_revision(&mut self, id: TaskId, revision: u64, evidence: Evidence, now: Tick) {
        let Some(t) = self.tasks.get_mut(&id) else { return; };
        if !t.state.active() || revision != t.revision || now < t.resumed_at || now < t.observed_at { return; }
        t.observed_at = now;
        if now >= t.spec.deadline { self.pause(id, EndReason::Deadline); return; }
        match evidence {
            Evidence::Satisfied => { self.finish(id, TaskState::Satisfied, EndReason::EffectObserved); return; }
            Evidence::Impossible => { self.pause(id, EndReason::Impossible); return; }
            Evidence::Remaining(r) => {
                t.best_remaining = Some(t.best_remaining.map_or(r, |b| b.min(r)));
                if t.attempt_best_remaining.is_some_and(|b| r < b) { t.last_progress = now; }
                t.attempt_best_remaining = Some(t.attempt_best_remaining.map_or(r, |b| b.min(r)));
                t.state = TaskState::Running;
            }
            Evidence::Progress | Evidence::Maintaining => { t.last_progress = now; t.state = TaskState::Running; }
            Evidence::Pending => { t.state = TaskState::Running; }
            Evidence::Unknown => { t.state = TaskState::Blocked; }
        }
        if now.saturating_sub(t.last_progress) >= t.spec.no_progress_limit { self.pause(id, EndReason::NoProgress); }
    }
    pub fn blocked(&mut self, id: TaskId) {
        if let Some(t) = self.tasks.get_mut(&id) { if t.state.active() { t.state = TaskState::Blocked; } }
    }
    pub fn pause(&mut self, id: TaskId, why: EndReason) {
        if self.task(id).is_some_and(|t| t.state.active()) { self.finish(id, TaskState::Paused, why); }
    }
    pub fn cancel(&mut self, id: TaskId) { self.finish(id, TaskState::Cancelled, EndReason::Cancelled); }
    fn finish(&mut self, id: TaskId, state: TaskState, why: EndReason) {
        let Some(t) = self.tasks.get_mut(&id) else { return; };
        if t.state.terminal() { return; }
        t.state = state;
        t.end = Some(why);
        for r in &t.spec.claims {
            if self.leases.get(r) == Some(&id) { self.leases.remove(r); }
        }
    }
}
