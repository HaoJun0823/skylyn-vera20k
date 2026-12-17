//! Economic tasks share the same coordinator and gateway as construction.
use super::reinforce::{Product, Roster};
use super::{Asset, HostSnapshot, Line, Order, Report, Role, Runtime};
use crate::core::*;
use crate::ra2::{
    CellKey,
    l0::{mining::ore_rank, plan_policy::BuildPlanItem as Item},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub struct Field {
    pub cell: CellKey,
    pub xy: (u16, u16),
    pub haul: i32,
    pub workers: usize,
}
pub struct District {
    pub vehicle: Line,
    pub roster: Option<Roster>,
    pub truck: Option<(i64, i64)>,
    pub fields: BTreeMap<ActorId, ((u16, u16), Vec<Field>)>,
    pub working: Vec<ActorId>,
}
struct Purchase {
    before: BTreeSet<i64>,
    cost: i64,
    kind: Product,
    task: TaskId,
    source: Asset,
    ty: i64,
    sent: Tick,
    taken: bool,
}
#[derive(Default)]
pub(super) struct Service {
    purchases_by_lane: BTreeMap<CommandScope, Purchase>,
    dispatched: BTreeMap<ActorId, (TaskId, Tick)>,
    purchases: u8,
    retry: Tick,
}
impl District {
    pub(super) fn line(&self, product: Product) -> Line {
        if product == Product::Infantry {
            self.roster.as_ref().map_or(Line::Contested, |r| r.infantry)
        } else {
            self.vehicle
        }
    }
}
impl Service {
    pub(super) fn reserved(&self) -> i64 {
        self.purchases_by_lane
            .values()
            .filter(|p| !p.taken)
            .map(|p| p.cost)
            .fold(0, i64::saturating_add)
    }

    pub(super) fn purchase_pending(&self) -> bool {
        !self.purchases_by_lane.is_empty()
    }
}
impl Runtime {
    pub(super) fn service(
        &mut self,
        f: &HostSnapshot,
        d: &District,
        sink: &mut impl CommandSink<Order>,
    ) -> Report {
        let active = |role| f.assets.iter().filter(move |a| a.ready && a.role == role);
        let miners = || f.assets.iter().filter(|a| a.role == Role::Truck);
        let mut settled = false;
        let mut expired = false;
        self.service.dispatched.retain(|actor, (task, sent)| {
            if !f.auth.permits(*actor, Domain::Forces) || !miners().any(|m| m.id == *actor) {
                self.l2.cancel(*task);
                return false;
            }
            if f.now.saturating_sub(*sent) >= 180 {
                self.l2.pause(*task, EndReason::NoProgress);
                expired = true;
                return false;
            }
            if d.working.contains(actor) {
                self.l2.observe(*task, Evidence::Satisfied, f.now);
                settled = true;
                return false;
            }

            true
        });
        if expired && !f.autonomous {
            return Report::Stopped("harvest mission unconfirmed");
        }
        for scope in [CommandScope::Vehicle, CommandScope::Infantry] {
            let Some(mut p) = self.service.purchases_by_lane.remove(&scope) else {
                continue;
            };
            let line = d.line(p.kind);
            let valid =
                f.assets.iter().any(|a| {
                    a.ready && a.id == p.source.id && a.ty == p.source.ty && a.cell == p.source.cell
                }) && self
                    .l2
                    .permits(p.task, p.source.id, Domain::Production, &f.auth, f.now);
            let arrived = if p.kind == Product::Miner {
                miners().any(|m| m.ty == p.ty && !p.before.contains(&m.id.native))
            } else {
                d.roster.as_ref().is_some_and(|r| {
                    r.mobile.iter().any(|(id, ty, kind)| {
                        *ty == p.ty && *kind == p.kind && !p.before.contains(&id.native)
                    })
                })
            };
            let action = if p.taken {
                Order::Collect(p.ty, p.kind)
            } else {
                Order::Train(p.ty, p.kind)
            };
            if line == Line::Empty && arrived {
                self.gateway.effect(scope, p.task, &action, f.now);
                self.l2.observe(p.task, Evidence::Satisfied, f.now);
                settled = true;
                continue;
            }
            if valid && line == Line::Ready(p.ty) && !p.taken {
                self.gateway.effect(scope, p.task, &action, f.now);
                p.sent = f.now;
                p.taken = true;
                let (task, collect) = (p.task, Order::Collect(p.ty, p.kind));
                self.service.purchases_by_lane.insert(scope, p);
                return self.issue_service(f, task, collect, sink);
            }
            let waiting = match line {
                Line::Empty => f.now.saturating_sub(p.sent) < 180,
                Line::Busy(ty) => !p.taken && ty == p.ty,
                Line::Ready(ty) => ty == p.ty && f.now.saturating_sub(p.sent) < 180,
                Line::Contested => false,
            };
            if valid && waiting {
                self.service.purchases_by_lane.insert(scope, p);
            } else {
                self.gateway.time_out(scope);
                self.l2.cancel(p.task);
                if !f.autonomous {
                    return Report::Stopped("mobile production changed or timed out");
                }
            }
        }
        if active(Role::Building(Item::Refinery)).next().is_none() {
            return Report::Waiting;
        }
        // Restore only a missing ordinary truck. Never purchase against a partial count.
        if (miners().next().is_none()
            || f.autonomous
                && miners().count() < active(Role::Building(Item::Refinery)).count() * 2
                && f.cash >= 2500)
            && f.now >= self.service.retry
            && (f.autonomous || !self.service.purchase_pending())
            && (f.autonomous || self.service.purchases < 2)
            && !self.gateway.pending(CommandScope::Vehicle)
            && d.vehicle == Line::Empty
            && (f.autonomous || f.line == Line::Empty && self.idle())
            && let Some((ty, cost)) = d.truck
            && cost <= f.cash.saturating_sub(self.committed())
            && let Some(a) = Product::Miner.producer(f)
        {
            self.service.purchases = self.service.purchases.saturating_add(1);
            return self.purchase(f, a, ty, cost, Product::Miner, sink);
        }
        for m in miners().filter(|m| m.ready) {
            if self.service.dispatched.contains_key(&m.id)
                || self
                    .gateway
                    .last(m.id)
                    .is_some_and(|p| f.now.saturating_sub(p.tick) < 240)
            {
                continue;
            }
            let Some((from, fields)) = d.fields.get(&m.id) else {
                continue;
            };
            let Some(field) = fields
                .iter()
                .min_by_key(|p| ore_rank(*from, p.xy, p.haul, p.workers))
            else {
                continue;
            };
            let goal = Order::Harvest {
                ty: m.ty,
                cell: field.cell,
            };
            let spec = TaskSpec {
                actor: m.id,
                domain: Domain::Forces,
                goal,
                claims: vec![],
                deadline: f.now.saturating_add(180),
                no_progress_limit: 180,
            };
            if let Ok(task) = self.l2.assign(spec, &f.auth, f.now) {
                self.service.dispatched.insert(m.id, (task, f.now));
                return self.issue_service(f, task, goal, sink);
            }
        }
        if (f.autonomous || self.idle())
            && f.now >= self.service.retry
            && (f.autonomous || !self.service.purchase_pending())
            && miners().next().is_some()
            && super::BUILD_PLAN_STEPS
                .iter()
                .take(4)
                .all(|s| active(Role::Building(s.item)).next().is_some())
            && active(Role::Yard).next().is_some()
            && let Some(roster) = &d.roster
            && let Some((a, c)) = roster.next(f, d, &self.gateway, self.committed())
        {
            return self.purchase(f, a, c.ty, c.cost, c.kind, sink);
        }
        if settled {
            Report::Observed
        } else {
            Report::Waiting
        }
    }
    pub(super) fn time_out_purchase(&mut self) {
        for (scope, _) in std::mem::take(&mut self.service.purchases_by_lane) {
            self.gateway.time_out(scope);
        }
    }

    fn purchase(
        &mut self,
        f: &HostSnapshot,
        source: Asset,
        ty: i64,
        cost: i64,
        kind: Product,
        sink: &mut impl CommandSink<Order>,
    ) -> Report {
        let goal = Order::Train(ty, kind);
        let spec = TaskSpec {
            actor: source.id,
            domain: Domain::Production,
            goal,
            claims: vec![Resource::Shared(kind.line().into())],
            deadline: f.now.saturating_add(3600),
            no_progress_limit: 3600,
        };
        let Ok(task) = self.l2.assign(spec, &f.auth, f.now) else {
            return Report::Stopped("production lease unavailable");
        };
        let scope = goal.scope(source.id).unwrap();
        let before = f.own_handles.iter().copied().collect();
        let result = self.issue_service(f, task, goal, sink);
        if result == Report::Submitted {
            self.service.purchases_by_lane.insert(
                scope,
                Purchase {
                    before,
                    cost,
                    kind,
                    task,
                    source,
                    ty,
                    sent: f.now,
                    taken: false,
                },
            );
        }
        result
    }

    fn issue_service(
        &mut self,
        f: &HostSnapshot,
        task: TaskId,
        action: Order,
        sink: &mut impl CommandSink<Order>,
    ) -> Report {
        let Some(t) = self.l2.task(task) else {
            return Report::Stopped("lost service task");
        };
        let actor = t.spec.actor;
        let p = Proposal {
            task,
            revision: t.revision,
            actor: t.spec.actor,
            domain: t.spec.domain,
            action,
        };
        match self.submit_order(p, f, sink) {
            Submit::Submitted => Report::Submitted,
            _ if f.autonomous && matches!(action, Order::Harvest { .. }) => {
                self.l2.cancel(task);
                self.service.dispatched.remove(&actor);
                Report::Waiting
            }
            _ if f.autonomous && matches!(action, Order::Train(..)) => {
                self.l2.cancel(task);
                self.service.retry = f.now.saturating_add(90);
                Report::Waiting
            }
            _ => Report::Stopped("service refused"),
        }
    }
}
