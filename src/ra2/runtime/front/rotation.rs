use super::*;
use crate::ra2::l0::advance_policy::{rotation_due, rotation_recovered};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Post {
    pub cell: CellKey,
    pub xy: Point,
}
#[derive(Default)]
pub(super) struct Rotation {
    history: BTreeMap<ActorId, (i64, u16)>,
    rests: BTreeMap<ActorId, (i64, Option<(TaskId, Post)>)>,
}
impl Rotation {
    pub(super) fn resting(&self, id: ActorId) -> bool {
        self.rests.contains_key(&id)
    }
}
impl Runtime {
    pub(super) fn rotate(
        &mut self,
        f: &HostSnapshot,
        front: &Front,
        available: bool,
        sink: &mut impl CommandSink<Order>,
    ) -> Report {
        let d = &mut self.director;
        let r = &mut d.rotation;
        let now = f.now;
        let mut candidates = vec![];
        r.history
            .retain(|id, _| front.units.iter().any(|u| u.id == *id));
        r.rests.retain(|id, (ty, task)| {
            if !front.units.iter().any(|u| u.id == *id && u.ty == *ty)
                || !f.auth.permits(*id, Domain::Forces)
            {
                if let Some((id, _)) = task {
                    self.l2.cancel(*id)
                }
                return false;
            }
            true
        });
        for u in &front.units {
            if !f.auth.permits(u.id, Domain::Forces) || u.id.session != self.session {
                continue;
            }
            let prev = r.history.insert(u.id, (u.ty, u.hp));
            let drop = prev
                .filter(|(ty, _)| *ty == u.ty)
                .map_or(0, |(_, p)| p.saturating_sub(u.hp));
            let danger = front.contacts.iter().any(|c| dist(c.xy, u.xy) <= 10);
            let exposed = danger || drop > 0;
            if let Some((_, pending)) = r.rests.get_mut(&u.id) {
                if let Some((task, post)) = *pending {
                    let left = dist(u.xy, post.xy);
                    self.l2.observe(
                        task,
                        if left <= 1 {
                            Evidence::Satisfied
                        } else {
                            Evidence::Remaining(left as u64)
                        },
                        now,
                    );
                    if self.l2.task(task).is_some_and(|t| t.state.active()) {
                        continue;
                    }
                    *pending = None;
                }
                if front.complete
                    && u.idle
                    && rotation_recovered(u.hp, &Fact::Known(!danger), &Fact::Known(false))
                {
                    r.rests.remove(&u.id);
                    d.cooldown.insert(u.id, now.saturating_add(60));
                }
                continue;
            }
            let managed = d.active.get(&u.id).is_some_and(|m| {
                m.ty == u.ty && self.l2.permits(m.task, u.id, Domain::Forces, &f.auth, now)
            });
            if !managed && !u.idle {
                continue;
            }
            if !rotation_due(u.hp, drop, false, false, exposed) && u.hp > 600 {
                continue;
            }
            if !available || !front.complete || !exposed || !u.interruptible || u.posts.is_empty() {
                if !exposed || u.posts.is_empty() || !u.interruptible {
                    if let Some(m) = d.active.remove(&u.id) {
                        self.l2.cancel(m.task)
                    }
                    r.rests.insert(u.id, (u.ty, None));
                }
                continue;
            }
            candidates.push(u);
        }
        candidates.sort_by_key(|u| (u.hp, u.id));
        for u in candidates {
            let separation = |xy| {
                front
                    .contacts
                    .iter()
                    .map(|c| dist(c.xy, xy))
                    .min()
                    .unwrap_or(i32::MAX)
            };
            let home = |xy| {
                front
                    .bases
                    .iter()
                    .map(|&b| dist(b, xy))
                    .min()
                    .unwrap_or(i32::MAX)
            };
            let Some(&post) = u
                .posts
                .iter()
                .filter(|p| {
                    home(p.xy) < home(u.xy)
                        && separation(p.xy) > separation(u.xy)
                        && !r
                            .rests
                            .values()
                            .any(|(_, a)| a.is_some_and(|(_, other)| other == **p))
                })
                .max_by_key(|p| (separation(p.xy), std::cmp::Reverse(home(p.xy)), p.cell))
            else {
                continue;
            };
            let action = Order::FallBack { ty: u.ty, post };
            let spec = TaskSpec {
                actor: u.id,
                domain: Domain::Forces,
                goal: action,
                claims: vec![Resource::Shared(format!("rally:{}", post.cell.0))],
                deadline: now.saturating_add(450),
                no_progress_limit: 120,
            };
            let replace = d.active.get(&u.id).map(|m| m.task).into_iter().collect();
            let Ok(ids) = self.l2.assign_replacing(vec![spec], &replace, &f.auth, now) else {
                continue;
            };
            let task = ids[0];
            d.active.remove(&u.id);
            r.rests.insert(u.id, (u.ty, Some((task, post))));
            let revision = self.l2.task(task).unwrap().revision;
            let result = self.gateway.submit(
                &self.l2,
                &f.auth,
                now,
                Proposal {
                    actor: u.id,
                    action,
                    domain: Domain::Forces,
                    task,
                    revision,
                },
                sink,
            );
            return if result == Submit::Submitted {
                Report::Submitted
            } else if f.autonomous {
                self.l2.cancel(task);
                r.rests.insert(u.id, (u.ty, None));
                Report::Waiting
            } else {
                Report::Stopped("withdrawal refused")
            };
        }
        Report::Waiting
    }
}
