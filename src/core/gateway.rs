use super::{ActorId, Authority, Coordinator, Domain, TaskId, Tick};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal<A> {
    pub task: TaskId,
    pub revision: u64,
    pub actor: ActorId,
    pub domain: Domain,
    pub action: A,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Submitted,
    Rejected,
    Deferred,
    Denied,
    Duplicate,
}
/// Bounded per-tick accounting of actual Gateway dispositions. Submitted
/// means immediate sink acceptance, not a queued native effect or success.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameAudit {
    pub tick: Tick,
    pub submitted: u64,
    pub rejected: u64,
    pub deferred: u64,
    pub denied: u64,
    pub duplicate: u64,
}
impl FrameAudit {
    pub fn host_attempts(self) -> u64 {
        self.submitted.saturating_add(self.rejected)
    }
    fn note(&mut self, s: Submit) {
        let count = match s {
            Submit::Submitted => &mut self.submitted,
            Submit::Rejected => &mut self.rejected,
            Submit::Deferred => &mut self.deferred,
            Submit::Denied => &mut self.denied,
            Submit::Duplicate => &mut self.duplicate,
        };
        *count = count.saturating_add(1);
    }
}
/// An immediate host return is not a task outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AttemptState {
    SubmitRejected,
    Sent,
    NativeAcceptedHint,
    NativeRefusedHint(i64),
    EffectObserved,
    TimedOutUnknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CommandScope {
    Building,
    Vehicle,
    Infantry,
    Defense,
    Naval,
    Aircraft,
    Deployment(i64),
    SpecialistTransport,
    SpecialistCapture,
    SpecialistRepair,
    SpecialistSpy,
    SpecialistGarrison,
    SpecialistConvoy,
    StrategicAbility,
    HospitalService,
    VehicleRepair,
    InfantryPose(i64),
}

/// Observation without a caller token. Even a unique match is only a hint.
#[derive(Clone, Copy)]
pub struct NativeReceipt {
    pub tick: Tick,
    pub subject: i64,
    pub code: i64,
    pub other: i64,
    pub cell: i64,
    pub type_id: i32,
    pub result: Result<(), i64>,
}

#[derive(Clone, Debug)]
pub struct Attempt<A> {
    pub state: AttemptState,
    pub id: u64,

    pub task: TaskId,
    pub revision: u64,
    pub action: A,
    pub tick: Tick,
    pub submitted: bool,
}
/// Host adapter implements this and rechecks its current native authority.
pub trait CommandSink<A> {
    fn submit(&mut self, actor: ActorId, action: &A) -> bool;
}
/// Only this path can invoke a sink from policy code. This slice implements
/// movement (idempotent); non-idempotent commands need stronger receipts.
pub struct Gateway<A> {
    sequence: u64,
    pub min_interval: Tick,
    last: BTreeMap<ActorId, Attempt<A>>,
    audit: Option<FrameAudit>,
    unresolved: BTreeMap<CommandScope, ActorId>,
}
impl<A: Clone + Eq> Gateway<A> {
    pub fn new(min_interval: Tick) -> Self {
        Self {
            sequence: 0,
            min_interval: min_interval.max(1),
            last: BTreeMap::new(),
            audit: None,
            unresolved: BTreeMap::new(),
        }
    }
    pub fn begin_frame(&mut self, now: Tick) {
        if self.audit.is_none_or(|a| now > a.tick) {
            self.audit = Some(FrameAudit {
                tick: now,
                ..Default::default()
            });
        }
    }
    pub fn audit(&self) -> Option<FrameAudit> {
        self.audit
    }
    fn note(&mut self, now: Tick, result: Submit) -> Submit {
        self.begin_frame(now);
        if let Some(a) = self.audit.as_mut().filter(|a| a.tick == now) {
            a.note(result);
        }
        result
    }
    pub fn prune(&mut self, now: Tick) {
        self.last.retain(|id, a| {
            self.unresolved.values().any(|actor| actor == id) || now.saturating_sub(a.tick) < 3600
        });
    }

    pub fn retain_unresolved(&mut self) {
        self.last
            .retain(|id, _| self.unresolved.values().any(|actor| actor == id));
    }

    pub fn pending(&self, scope: CommandScope) -> bool {
        self.unresolved.contains_key(&scope)
    }
    /// Inspection only: the domain must provide current native evidence
    /// before removing a retained irreversible attempt.
    pub(crate) fn pending_attempt(&self, scope: CommandScope) -> Option<&Attempt<A>> {
        self.unresolved.get(&scope).and_then(|id| self.last.get(id))
    }

    pub fn submit_guarded<G>(
        &mut self,
        scope: CommandScope,
        l2: &Coordinator<G>,
        auth: &Authority,
        now: Tick,
        proposal: Proposal<A>,
        sink: &mut impl CommandSink<A>,
    ) -> Submit {
        if self.pending(scope) {
            return self.note(now, Submit::Deferred);
        }
        let actor = proposal.actor;
        let result = self.submit(l2, auth, now, proposal, sink);
        if result == Submit::Submitted {
            self.unresolved.insert(scope, actor);
        }
        result
    }

    /// Release only on a domain effect belonging to the exact pending action.
    pub fn effect(&mut self, scope: CommandScope, task: TaskId, action: &A, now: Tick) -> bool {
        let Some(attempt) = self
            .unresolved
            .get(&scope)
            .and_then(|id| self.last.get_mut(id))
        else {
            return false;
        };
        if attempt.task != task || &attempt.action != action || now <= attempt.tick {
            return false;
        }
        attempt.state = AttemptState::EffectObserved;
        self.unresolved.remove(&scope);
        true
    }

    /// Observe the exact native intent of a reversible order. This is not
    /// task completion or causality, and cannot release guarded obligations.
    pub fn observe_reversible(&mut self, actor: ActorId, task: TaskId, revision: u64,
        action: &A, now: Tick) -> bool {
        if self.unresolved.values().any(|a| *a == actor) { return false; }
        let Some(attempt) = self.last.get_mut(&actor) else { return false; };
        if !attempt.submitted || attempt.task != task || attempt.revision != revision
            || &attempt.action != action || now <= attempt.tick { return false; }
        attempt.state = AttemptState::EffectObserved;
        true
    }

    pub fn time_out(&mut self, scope: CommandScope) {
        if let Some(attempt) = self
            .unresolved
            .get(&scope)
            .and_then(|id| self.last.get_mut(id))
        {
            attempt.state = AttemptState::TimedOutUnknown;
        }
    }

    pub fn receipt(
        &mut self,
        receipt: NativeReceipt,
        matches: impl Fn(ActorId, &A, NativeReceipt) -> bool,
    ) -> bool {
        let mut found = self.last.iter_mut().filter(|(actor, a)| {
            a.state == AttemptState::Sent
                && receipt.tick >= a.tick
                && receipt.tick - a.tick <= 120
                && matches(**actor, &a.action, receipt)
        });
        if let Some((_, attempt)) = found.next()
            && found.next().is_none()
        {
            attempt.state = match receipt.result {
                Ok(()) => AttemptState::NativeAcceptedHint,
                Err(reason) => AttemptState::NativeRefusedHint(reason),
            };
            true
        } else {
            false
        }
    }
    pub fn last(&self, actor: ActorId) -> Option<&Attempt<A>> {
        self.last.get(&actor)
    }
    pub fn submit<G>(
        &mut self,
        l2: &Coordinator<G>,
        auth: &Authority,
        now: Tick,
        p: Proposal<A>,
        sink: &mut impl CommandSink<A>,
    ) -> Submit {
        let result = self.submit_impl(l2, auth, now, p, sink, false);
        self.note(now, result)
    }
    /// Explicit retry of an idempotent action after positive current host
    /// observation that its native intent is no longer in effect. The domain
    /// caller must never use this path for a non-idempotent production order.
    pub(crate) fn retry_idempotent<G>(
        &mut self,
        l2: &Coordinator<G>,
        auth: &Authority,
        now: Tick,
        p: Proposal<A>,
        sink: &mut impl CommandSink<A>,
    ) -> Submit {
        let result = self.submit_impl(l2, auth, now, p, sink, true);
        self.note(now, result)
    }
    fn submit_impl<G>(
        &mut self,
        l2: &Coordinator<G>,
        auth: &Authority,
        now: Tick,
        p: Proposal<A>,
        sink: &mut impl CommandSink<A>,
        retry: bool,
    ) -> Submit {
        if !l2.permits_revision(p.task, p.revision, p.actor, p.domain, auth, now) {
            return Submit::Denied;
        }
        if self.unresolved.iter().any(|(scope,actor)| *actor==p.actor
            || actor.native==p.actor.native && matches!(scope,
                CommandScope::Deployment(_)|CommandScope::SpecialistTransport|
                CommandScope::SpecialistCapture|CommandScope::SpecialistRepair|
                CommandScope::SpecialistSpy|CommandScope::SpecialistGarrison|CommandScope::SpecialistConvoy|CommandScope::HospitalService|CommandScope::VehicleRepair|CommandScope::InfantryPose(_))) {
            return Submit::Deferred;
        }
        if let Some(last) = self.last.get(&p.actor) {
            if last.submitted
                && last.task == p.task
                && last.revision == p.revision
                && last.action == p.action
                && !retry
            {
                return Submit::Duplicate;
            }
            if now.saturating_sub(last.tick)
                < if last.submitted {
                    self.min_interval
                } else {
                    self.min_interval.max(30)
                }
            {
                return Submit::Deferred;
            }
        }
        self.sequence = self.sequence.saturating_add(1);
        let accepted = sink.submit(p.actor, &p.action);
        self.last.insert(
            p.actor,
            Attempt {
                id: self.sequence,
                state: if accepted {
                    AttemptState::Sent
                } else {
                    AttemptState::SubmitRejected
                },
                task: p.task,
                revision: p.revision,
                action: p.action,
                tick: now,
                submitted: accepted,
            },
        );
        if accepted {
            Submit::Submitted
        } else {
            Submit::Rejected
        }
    }
}
