//! Limited ground response: the objective is a rally area, never a kill claim.
pub mod rotation;
pub mod tactical;
mod engagement;
mod formation;
use super::{HostSnapshot, Order, Report, Runtime};
use crate::core::*;
use crate::ra2::{
    CellKey,
    l0::{
        site_risk::cell_distance as dist,
        strategy_policy::{ARMY_TO_ATTACK, BASE_RAID_CELLS},
    },
};
use std::collections::{BTreeMap, BTreeSet};
type Point = (u16, u16);
#[derive(Clone)]
pub struct Unit {
    pub id: ActorId,
    pub ty: i64,
    pub xy: Point,
    pub idle: bool,
    pub firing: bool,
    pub target: Option<i64>,
    pub hp: u16,
    pub interruptible: bool,
    pub posts: Vec<rotation::Post>,
    pub cell: CellKey,
    pub native: Option<tactical::NativeIntent>,
    pub tactical: Option<tactical::Slice>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Contact {
    pub target: i64,
    /// Current visible type and absolute HP; zero is unknown (Copilot).
    pub ty: i64,
    pub hp: i64,
    pub cell: CellKey,
    pub xy: Point,
    pub building: bool,
}
pub struct Front {
    pub points: Vec<(CellKey, Point)>,
    pub units: Vec<Unit>,
    pub bases: Vec<Point>,
    pub contacts: Vec<Contact>,
    pub complete: bool,
    /// Positive current-sight reads of known coordinate objectives.
    pub scout_seen: Vec<CellKey>,
}
struct March {
    task: TaskId,
    ty: i64,
    goal: Contact,
}
#[derive(Default)]
pub(super) struct Director {
    scouts: BTreeMap<ActorId, (TaskId, Point)>,
    seen: BTreeMap<Point, Tick>,
    contacts_seen: BTreeMap<i64, Tick>,
    rotation: rotation::Rotation,
    active: BTreeMap<ActorId, March>,
    cooldown: BTreeMap<ActorId, Tick>,
    wave: Option<(Contact, BTreeSet<ActorId>, Tick)>,
    engagement: engagement::State,
}
impl Unit {
    fn proposal(&self, goal: Contact) -> Order {
        if self.target == Some(goal.target) {
            Order::Attack { ty: self.ty, goal }
        } else {
            Order::Advance { ty: self.ty, goal }
        }
    }
}
impl Front {
    fn local(&self, c: Contact) -> bool {
        self.bases.iter().any(|&b| dist(b, c.xy) <= BASE_RAID_CELLS)
    }
}
impl Runtime {
    pub(super) fn respond(
        &mut self,
        f: &HostSnapshot,
        front: &Front,
        available: bool,
        sink: &mut impl CommandSink<Order>,
    ) -> Report {
        if f.autonomous {
            return self.respond_bot(f, front, available, sink);
        }
        let now = f.now;
        let outcome = self.rotate(f, front, available, sink);
        let d = &mut self.director;
        d.scouts.retain(|&id, (task, point)| {
            let Some(unit) = front
                .units
                .iter()
                .find(|u| u.id == id && f.auth.permits(id, Domain::Forces))
            else {
                self.l2.cancel(*task);
                return false;
            };
            let left = dist(unit.xy, *point);
            self.l2.observe(
                *task,
                if left <= 4 {
                    Evidence::Satisfied
                } else {
                    Evidence::Remaining(left as u64)
                },
                now,
            );
            let live = self.l2.task(*task).is_some_and(|t| t.state.active());
            if !live {
                self.l2.cancel(*task);
                d.seen.insert(*point, now.saturating_add(1800));
            }
            live
        });
        d.contacts_seen
            .retain(|_, at| now.saturating_sub(*at) < 180);
        for contact in &front.contacts {
            d.contacts_seen.insert(contact.target, now);
        }
        d.cooldown.retain(|_, until| now < *until);
        d.active.retain(|&id, m| {
            let Some(unit) = front.units.iter().find(|u| u.id == id && u.ty == m.ty) else {
                self.l2.cancel(m.task);
                return false;
            };
            let target = front.contacts.iter().find(|c| c.target == m.goal.target);
            let recent = d.contacts_seen.contains_key(&m.goal.target);
            if !f.auth.permits(id, Domain::Forces)
                || target.is_some_and(|c| dist(c.xy, m.goal.xy) > 6)
                || (target.is_none() && !recent)
            {
                self.l2.cancel(m.task);
                d.cooldown.insert(id, now.saturating_add(60));
                return false;
            }
            if target.is_none() {
                // Keep the commitment briefly while visibility is unknown.
                // A stale contact can never supply an order target or an effect.
                self.l2.observe(m.task, Evidence::Unknown, now);
                return self.l2.task(m.task).is_some_and(|t| t.state.active());
            }
            let distance = dist(unit.xy, m.goal.xy);
            self.l2.observe(
                m.task,
                if distance <= 2 {
                    Evidence::Satisfied
                } else {
                    Evidence::Remaining(distance as u64)
                },
                now,
            );
            let live = self.l2.task(m.task).is_some_and(|t| t.state.active());
            if !live {
                d.cooldown.insert(id, now.saturating_add(180));
            }
            live
        });
        if outcome != Report::Waiting {
            return outcome;
        }
        if !available || front.bases.is_empty() {
            return Report::Waiting;
        }
        let ready = |u: &&Unit| {
            u.id.session == self.session
                && u.idle
                && !u.firing
                && u.hp > 600
                && !d.rotation.resting(u.id)
                && f.auth.permits(u.id, Domain::Forces)
                && !d.scouts.contains_key(&u.id)
                && !d.active.contains_key(&u.id)
                && !d.cooldown.contains_key(&u.id)
        };
        let mut free: Vec<_> = front.units.iter().filter(ready).collect();
        let Some(first) = free.first() else {
            return Report::Waiting;
        };
        let raid = front
            .contacts
            .iter()
            .filter(|&&c| front.local(c))
            .min_by_key(|c| (front.bases.iter().map(|&b| dist(b, c.xy)).min(), c.target))
            .copied();
        if f.autonomous
            && raid.is_none()
            && !front.contacts.iter().any(|c| c.building)
            && !self.strategy.protecting_base()
            && free.len() >= 6
            && d.scouts.len() < 2
            && crate::ra2::l0::recon_policy::spare_search_slots(free.len(), d.scouts.len(), false)
                > 0
        {
            let scout = *first;
            if let Some(&(cell, xy)) = front
                .points
                .iter()
                .filter(|(_, xy)| {
                    front.bases.iter().all(|b| dist(*b, *xy) > 24)
                        && !d.scouts.values().any(|(_, p)| p == xy)
                        && d.seen.get(xy).is_none_or(|t| now >= *t)
                })
                .min_by_key(|(_, p)| (dist(scout.xy, *p), *p))
            {
                let action = Order::Scout { ty: scout.ty, cell };
                let spec = TaskSpec {
                    actor: scout.id,
                    domain: Domain::Forces,
                    goal: action,
                    claims: vec![Resource::Shared(format!("scout:{}", cell.0))],
                    deadline: now.saturating_add(1800),
                    no_progress_limit: 300,
                };
                if let Ok(task) = self.l2.assign(spec, &f.auth, now) {
                    let revision = self.l2.task(task).unwrap().revision;
                    if self.gateway.submit(
                        &self.l2,
                        &f.auth,
                        now,
                        Proposal {
                            task,
                            revision,
                            actor: scout.id,
                            domain: Domain::Forces,
                            action,
                        },
                        sink,
                    ) == Submit::Submitted
                    {
                        d.scouts.insert(scout.id, (task, xy));
                        return Report::Submitted;
                    }
                    self.l2.cancel(task);
                    d.seen.insert(xy, now.saturating_add(300));
                }
            }
        }
        let goal = if let Some(local) = raid {
            d.wave = None;
            if d.active
                .values()
                .filter(|m| m.goal.target == local.target)
                .count()
                >= 3
            {
                return Report::Waiting;
            }
            free.retain(|u| dist(u.xy, local.xy) <= BASE_RAID_CELLS * 2);
            local
        } else {
            if d.wave
                .as_ref()
                .is_some_and(|(g, _, end)| now >= *end || !front.contacts.contains(g))
            {
                d.wave = None
            }
            if d.wave.is_none() && free.len() >= ARMY_TO_ATTACK {
                let Some(&goal) = front
                    .contacts
                    .iter()
                    .filter(|c| c.building)
                    .min_by_key(|c| (dist(c.xy, first.xy), c.target))
                else {
                    return Report::Waiting;
                };
                d.wave = Some((
                    goal,
                    free.iter().take(ARMY_TO_ATTACK).map(|u| u.id).collect(),
                    now.saturating_add(450),
                ));
            }
            let Some((goal, members, _)) = &d.wave else {
                return Report::Waiting;
            };
            free.retain(|u| members.contains(&u.id));
            *goal
        };
        let Some(u) = free
            .into_iter()
            .filter(|u| dist(u.xy, goal.xy) > 2)
            .min_by_key(|u| (dist(u.xy, goal.xy), u.id))
        else {
            return Report::Waiting;
        };
        let action = u.proposal(goal);
        let spec = TaskSpec {
            actor: u.id,
            domain: Domain::Forces,
            goal: action,
            claims: vec![],
            deadline: now.saturating_add(900),
            no_progress_limit: 180,
        };
        let Ok(task) = self.l2.assign(spec, &f.auth, now) else {
            return Report::Waiting;
        };
        if let Some((_, members, _)) = &mut d.wave {
            members.remove(&u.id);
        }
        d.active.insert(
            u.id,
            March {
                task,
                ty: u.ty,
                goal,
            },
        );
        let revision = self.l2.task(task).unwrap().revision;
        match self.gateway.submit(
            &self.l2,
            &f.auth,
            now,
            Proposal {
                task,
                revision,
                actor: u.id,
                domain: Domain::Forces,
                action,
            },
            sink,
        ) {
            Submit::Submitted => Report::Submitted,
            _ if f.autonomous => {
                self.l2.cancel(task);
                d.active.remove(&u.id);
                d.cooldown.insert(u.id, now.saturating_add(90));
                Report::Waiting
            }
            _ => Report::Stopped("advance refused"),
        }
    }
}
