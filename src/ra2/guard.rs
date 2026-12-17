//! Default guard belongs to L2. It is an ordinary exclusive, replaceable
//! task, not an independent strategic agent or a second active assignment.
use crate::core::*;
use super::world::{Goal,World};
use std::collections::BTreeSet;

pub(crate) fn replacement(l2:&Coordinator<Goal>, actor:ActorId)->BTreeSet<TaskId> {
    l2.holder(&Resource::Actor(actor)).filter(|&id|l2.task(id).is_some_and(|t|
        t.state.active() && matches!(&t.spec.goal,Goal::Guard{..})))
        .into_iter().collect()
}
pub(crate) fn has_non_guard_lease(l2:&Coordinator<Goal>,actor:ActorId)->bool {
    l2.holder(&Resource::Actor(actor)).is_some_and(|id|!replacement(l2,actor).contains(&id))
}
pub(crate) fn assign_idle(l2:&mut Coordinator<Goal>,world:&World,may_control:impl Fn(ActorId)->bool) {
    if world.tick==Tick::MAX {return;}
    for (&actor,facts) in &world.actors {
        if !world.authority.permits(actor,Domain::Forces) || !may_control(actor)
            || facts.position.known().is_none() || l2.holder(&Resource::Actor(actor)).is_some() {continue;}
        let _=l2.assign(TaskSpec{actor,domain:Domain::Forces,goal:Goal::Guard{anchor:facts.xy},claims:vec![],
            deadline:Tick::MAX,no_progress_limit:180},&world.authority,world.tick);
    }
}
