//! Read-only task-utilization receipt aggregation migrated from Legacy
//! `assist/task_receipt.rs`. The host resolves native targets, destinations,
//! tracked intent, squad membership, and job phases; no scheduler is added.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackedIntent {
    Guard,
    Deploy,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActivityFacts {
    pub native_target: bool,
    pub native_destination: bool,
    pub live_intent: Option<TrackedIntent>,
    pub held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Target,
    Destination,
    ParkedIntent,
    OtherIntent,
    Held,
    Unclaimed,
}

/// Preserve Legacy precedence. Destination objects must be projected as a
/// native destination by the host before this classification.
pub const fn classify_activity(facts: ActivityFacts) -> Activity {
    if facts.native_target {
        Activity::Target
    } else if facts.native_destination {
        Activity::Destination
    } else if matches!(facts.live_intent, Some(TrackedIntent::Guard | TrackedIntent::Deploy)) {
        Activity::ParkedIntent
    } else if facts.live_intent.is_some() {
        Activity::OtherIntent
    } else if facts.held {
        Activity::Held
    } else {
        Activity::Unclaimed
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActivityCounts {
    pub eligible: usize,
    pub native_target: usize,
    pub native_destination: usize,
    pub no_goal_parked_intent: usize,
    pub no_goal_other_intent: usize,
    pub no_goal_held: usize,
    pub no_goal_unclaimed: usize,
    pub front_assigned: usize,
    pub front_no_goal: usize,
}

impl ActivityCounts {
    fn record(&mut self, activity: Activity, front: bool) {
        self.eligible = self.eligible.saturating_add(1);
        match activity {
            Activity::Target => self.native_target = self.native_target.saturating_add(1),
            Activity::Destination => {
                self.native_destination = self.native_destination.saturating_add(1);
            }
            Activity::ParkedIntent => {
                self.no_goal_parked_intent = self.no_goal_parked_intent.saturating_add(1);
            }
            Activity::OtherIntent => {
                self.no_goal_other_intent = self.no_goal_other_intent.saturating_add(1);
            }
            Activity::Held => self.no_goal_held = self.no_goal_held.saturating_add(1),
            Activity::Unclaimed => {
                self.no_goal_unclaimed = self.no_goal_unclaimed.saturating_add(1);
            }
        }
        if front {
            self.front_assigned = self.front_assigned.saturating_add(1);
            if !matches!(activity, Activity::Target | Activity::Destination) {
                self.front_no_goal = self.front_no_goal.saturating_add(1);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TaskReceiptUnit<'a> {
    pub actor: u64,
    pub main_available: bool,
    pub activity: ActivityFacts,
    pub front_assigned: bool,
    pub squad_ids: &'a [u64],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobFact {
    pub kind: u16,
    pub phase: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskReceipt {
    pub main: ActivityCounts,
    pub by_squad: BTreeMap<u64, ActivityCounts>,
    pub no_squad: ActivityCounts,
    pub multiple_squad_memberships: usize,
    pub jobs: usize,
    pub jobs_by_kind: BTreeMap<u16, usize>,
    pub jobs_by_phase: BTreeMap<u16, usize>,
}

pub fn aggregate_task_receipt(
    squad_ids: &[u64],
    units: &[TaskReceiptUnit<'_>],
    jobs: &[JobFact],
) -> TaskReceipt {
    let mut receipt = TaskReceipt {
        by_squad: squad_ids.iter().copied()
            .map(|id| (id, ActivityCounts::default()))
            .collect(),
        ..TaskReceipt::default()
    };
    for unit in units.iter().filter(|unit| unit.main_available) {
        let activity = classify_activity(unit.activity);
        receipt.main.record(activity, unit.front_assigned);
        let mut memberships = 0usize;
        for &squad in squad_ids {
            if !unit.squad_ids.contains(&squad) { continue; }
            receipt.by_squad.entry(squad).or_default()
                .record(activity, unit.front_assigned);
            memberships = memberships.saturating_add(1);
        }
        if memberships == 0 {
            receipt.no_squad.record(activity, unit.front_assigned);
        } else if memberships > 1 {
            receipt.multiple_squad_memberships =
                receipt.multiple_squad_memberships.saturating_add(1);
        }
    }
    receipt.jobs = jobs.len();
    for job in jobs {
        *receipt.jobs_by_kind.entry(job.kind).or_default() += 1;
        *receipt.jobs_by_phase.entry(job.phase).or_default() += 1;
    }
    receipt
}
