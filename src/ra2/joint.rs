//! Evidence-led joint capture of one explicit L1 prize. L2 owns every lease;
//! this record only groups the existing independent tasks, never submits orders.
//! Adapted from legacy assist/joint_ops and capture_access.
use crate::core::{ActorId, Evidence, TaskId, Tick, Domain};
use super::{world::World, capture, breach, l0::asset_policy};

pub const MAX_OPERATIONS: usize = 32;
pub const MAX_SCREENS: usize = 8;

#[derive(Clone, Debug)]
pub struct JointRequest {
    pub target: ActorId,
    pub engineer: ActorId,
    pub screens: Vec<ActorId>,
    pub breaker: Option<ActorId>,
    pub deadline: Tick,
    pub no_progress_limit: Tick,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Screening, Clearance, Approach, AwaitingEvidence }
#[derive(Clone, Debug)]
pub struct JointCapture {
    pub target: ActorId,
    pub capture: TaskId,
    pub screens: Vec<TaskId>,
    pub clearance: Option<TaskId>,
    pub stage: Stage,
    pub(crate) screen_credit: bool,
    pub(crate) clearance_credit: bool,
}
impl JointCapture {
    pub fn tasks(&self) -> impl Iterator<Item=TaskId> + '_ {
        self.screens.iter().copied().chain(self.clearance).chain(std::iter::once(self.capture))
    }
}
/// Current hostile and visible capturable site, even if unsafe or walled.
/// An unresolved site never licenses a new support order.
pub fn visible_prize(w: &World, target: ActorId) -> bool {
    capture::evidence(w,target)==Evidence::Pending
        && matches!(asset_policy::status(w,target),asset_policy::Status::Threatened|asset_policy::Status::Open)
}
/// A nearby wall is not proof of blockage. Require the exact engineer's
/// positive native perimeter/ready witness as well as the current site fact.
/// Disagreement is unresolved, not permission to shoot another overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access { Open, Blocked, Unresolved }
pub fn access(w:&World, engineer:ActorId,target:ActorId)->Access {
    if !visible_prize(w,target) || !capture::eligible(w,engineer,target)
        || !w.authority.permits(engineer,Domain::Forces) { return Access::Unresolved; }
    let Some(a)=w.capture.as_ref().and_then(|f|f.access.get(&(engineer,target))) else {
        return Access::Unresolved;
    };
    let positive=a.ready.known()==Some(&true)
        || a.entrances.iter().any(|e|e.reachable.known()==Some(&true));
    let negative=a.ready.known()==Some(&false)
        && a.entrances.iter().all(|e|e.reachable.known()==Some(&false));
    let wall=asset_policy::current(w).and_then(|f|f.sites.get(&target)).and_then(|s|s.walled.known());
    match (breach::evidence(w,target),wall,positive,negative) {
        (Evidence::Satisfied,Some(false),true,_)=>Access::Open,
        (Evidence::Pending,Some(true),false,true)=>Access::Blocked,
        _=>Access::Unresolved,
    }
}
