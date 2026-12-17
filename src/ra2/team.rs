//! L2 team membership is a coordination relation, never a composite Actor.
use super::{guard, l0, production::DecisionId, world::{Goal, World}};
use crate::core::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TeamId(pub u64);

#[derive(Clone, Debug)]
pub struct Team {
    pub id: TeamId,
    pub source: DecisionId,
    pub members: BTreeSet<ActorId>,
    pub assignments: BTreeMap<ActorId, TaskId>,
    epoch: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TeamError {
    Empty,
    UnknownTeam,
    NotDelivered,
    Unavailable(ActorId),
    MemberConflict(ActorId),
    GoalMismatch,
    Assign(AssignError),
    IdExhausted,
}

pub(crate) struct TeamBook {
    next: u64,
    teams: BTreeMap<TeamId, Team>,
    owners: BTreeMap<ActorId, TeamId>,
}
impl Default for TeamBook {
    fn default() -> Self {
        Self { next: 1, teams: BTreeMap::new(), owners: BTreeMap::new() }
    }
}
impl TeamBook {
    pub fn get(&self, id: TeamId) -> Option<&Team> { self.teams.get(&id) }
    pub fn owner(&self, actor: ActorId) -> Option<TeamId> { self.owners.get(&actor).copied() }
    pub fn assemble(&mut self, source: DecisionId, members: BTreeSet<ActorId>,
        delivered: &BTreeSet<ActorId>, world: &World, l2: &Coordinator<Goal>)
        -> Result<TeamId, TeamError>
    {
        if members.is_empty() { return Err(TeamError::Empty); }
        if !members.is_subset(delivered) { return Err(TeamError::NotDelivered); }
        for &actor in &members {
            if !world.authority.permits(actor, Domain::Forces)
                || !world.production.handoff_ready.contains(&actor)
                || !world.actors.get(&actor).is_some_and(|f| f.position.known().is_some())
            { return Err(TeamError::Unavailable(actor)); }
            if self.owners.contains_key(&actor) || guard::has_non_guard_lease(l2,actor) {
                return Err(TeamError::MemberConflict(actor));
            }
        }
        let id = TeamId(self.next);
        self.next = self.next.checked_add(1).ok_or(TeamError::IdExhausted)?;
        for &actor in &members { self.owners.insert(actor, id); }
        self.teams.insert(id, Team { id, source, members,
            assignments: BTreeMap::new(), epoch: world.authority.epoch });
        Ok(id)
    }
    /// The caller explicitly chooses each member's objective. L2 reserves
    /// all-or-none. L3 independently chooses the route of each physical unit.
    pub fn assign(&mut self, id: TeamId, goals: BTreeMap<ActorId, Goal>, deadline: Tick,
        no_progress_limit: Tick, world: &World, l2: &mut Coordinator<Goal>)
        -> Result<Vec<TaskId>, TeamError>
    {
        let team = self.teams.get_mut(&id).ok_or(TeamError::UnknownTeam)?;
        if team.epoch != world.authority.epoch || team.members.is_empty()
            || goals.keys().copied().collect::<BTreeSet<_>>() != team.members
        { return Err(TeamError::GoalMismatch); }
        let mut specs = Vec::new();
        let mut replacements=BTreeSet::new();
        for (&actor, goal) in &goals {
            if !world.production.handoff_ready.contains(&actor)
                || l0::task_candidates(world, goal, &[actor]).is_empty() {
                return Err(TeamError::Unavailable(actor));
            }
            replacements.extend(guard::replacement(l2,actor));
            specs.push(TaskSpec { actor, domain: Domain::Forces, goal: goal.clone(),
                claims: vec![], deadline, no_progress_limit });
        }
        let ids = l2.assign_replacing(specs, &replacements, &world.authority, world.tick).map_err(TeamError::Assign)?;
        for &old in team.assignments.values() { l2.cancel(old); }
        team.assignments = goals.keys().copied().zip(ids.iter().copied()).collect();
        Ok(ids)
    }
    pub fn detach(&mut self, id: TeamId, actor: ActorId, l2: &mut Coordinator<Goal>) {
        if let Some(team) = self.teams.get_mut(&id) {
            if !team.members.remove(&actor) { return; }
            if let Some(t) = team.assignments.remove(&actor) { l2.cancel(t); }
            if self.owners.get(&actor) == Some(&id) { self.owners.remove(&actor); }
        }
    }
    pub fn reconcile(&mut self, world: &World, l2: &mut Coordinator<Goal>) {
        let remove: Vec<_> = self.teams.iter().flat_map(|(&id, team)| {
            team.members.iter().filter(move |&&a| team.epoch != world.authority.epoch
                || !world.authority.permits(a, Domain::Forces)).map(move |&a| (id, a))
        }).collect();
        for (id, actor) in remove { self.detach(id, actor, l2); }
    }
    pub fn clear(&mut self, l2: &mut Coordinator<Goal>) {
        for team in self.teams.values() {
            for &task in team.assignments.values() { l2.cancel(task); }
        }
        self.teams.clear();
        self.owners.clear();
        // Never recycle a team identity during the same Controller lifetime.
    }
}
