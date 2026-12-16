use super::{ActorId, Authority, Coordinator, Domain, TaskId, Tick};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal<A> {
    pub task: TaskId,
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
/// An immediate host return is not a task outcome.
#[derive(Clone, Debug)]
pub struct Attempt<A> {
    pub task: TaskId,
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
    pub min_interval: Tick,
    last: BTreeMap<ActorId, Attempt<A>>,
}
impl<A: Clone + Eq> Gateway<A> {
    pub fn new(min_interval: Tick) -> Self {
        Self {
            min_interval: min_interval.max(1),
            last: BTreeMap::new(),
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
        if !l2.permits(p.task, p.actor, p.domain, auth, now) {
            return Submit::Denied;
        }
        if let Some(last) = self.last.get(&p.actor) {
            if last.task == p.task && last.action == p.action {
                return Submit::Duplicate;
            }
            if now.saturating_sub(last.tick) < self.min_interval {
                return Submit::Deferred;
            }
        }
        let accepted = sink.submit(p.actor, &p.action);
        self.last.insert(
            p.actor,
            Attempt {
                task: p.task,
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
