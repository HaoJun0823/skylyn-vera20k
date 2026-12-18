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
/// A bounded positive observation of nearby ore. The native SDK exposes
/// currency value, not growth stage; one positive tile proves at least one
/// stage. Do not use this lower bound as a complete map stock measurement.
#[derive(Clone, Debug)]
pub struct OreEvidence {
    pub at: Tick,
    pub bays: Vec<ActorId>,
    pub lower_stock: u32,
    pub mean_distance: u32,
    pub complete: bool,
}
impl OreEvidence {
    pub fn targets(&self, bays: usize) -> crate::ra2::l0::ore::Targets {
        // A sample mean is not the stage-weighted native haul mean. Use
        // the distance-neutral formula for the provable stock lower bound.
        crate::ra2::l0::ore::targets(self.lower_stock, 0, bays)
    }
}
pub(super) fn bay_ids(assets: &[Asset]) -> Vec<ActorId> {
    let mut bays: Vec<_> = assets.iter().filter(|a| a.ready && a.role == Role::Building(Item::Refinery))
        .map(|a| a.id).collect();
    bays.sort_unstable();
    bays
}
pub struct District {
    pub vehicle: Line,
    pub roster: Option<Roster>,
    pub truck: Option<(i64, i64)>,
    pub fields: BTreeMap<ActorId, ((u16, u16), Vec<Field>)>,
    pub working: Vec<ActorId>,
    pub ore: Option<OreEvidence>,
    /// Positive count of loaded miners beyond one per nearby owned destination.
    /// None denotes incomplete native observations, not zero congestion.
    pub bay_waiting: Option<usize>,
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
    paid: bool,
}
#[derive(Default)]
pub(super) struct Service {
    purchases_by_lane: BTreeMap<CommandScope, Purchase>,
    dispatched: BTreeMap<ActorId, (TaskId, Tick)>,
    purchases: u8,
    lane_retry: BTreeMap<CommandScope,Tick>,
    mix: Option<(Tick, (usize, usize))>,
    matchup_after: Tick,
}
impl District {
    pub(super) fn line(&self, f: &HostSnapshot, product: Product) -> Line {
        if f.native_land.is_some() { return f.native_line(product.scope()); }
        match product {
            Product::Infantry => self.roster.as_ref().map_or(Line::Contested, |r| r.infantry),
            Product::Miner | Product::Armor | Product::Maker => self.vehicle,
            Product::Naval => f.auxiliary.naval,
            Product::Aircraft => f.auxiliary.aircraft,
        }
    }
}
impl Service {
    pub(super) fn detached_deliveries(&self)->impl Iterator<Item=super::recovery::Delivery>+'_{
        self.purchases_by_lane.iter().map(|(&scope,p)|super::recovery::Delivery{
            scope,task:p.task,action:if p.taken{Order::Collect(p.ty,p.kind)}else{Order::Train(p.ty,p.kind)},
            sent:p.sent,ty:p.ty,before:p.before.clone(),
        })
    }
    pub(super) fn unpaid_quotes(&self) -> impl Iterator<Item = (CommandScope, i64, i64, Tick)> + '_ {
        self.purchases_by_lane.iter().filter(|(_, p)| !p.paid && !p.taken)
            .map(|(&scope, p)| (scope, p.ty, p.cost, p.sent))
    }
    pub(super) fn reserved(&self) -> i64 {
        self.purchases_by_lane
            .values()
            .filter(|p| !p.paid)
            .map(|p| p.cost)
            .fold(0, i64::saturating_add)
    }

    pub(super) fn reserved_for(&self,f:&HostSnapshot)->i64{
        self.purchases_by_lane.values().filter(|p|!p.paid
            &&!(f.now>p.sent&&f.stamp.tick==f.now&&f.native_line(p.kind.scope())==Line::Ready(p.ty)))
            .map(|p|p.cost).fold(0,i64::saturating_add)
    }
    pub(super) fn observe_paid(&mut self,f:&HostSnapshot){
        for p in self.purchases_by_lane.values_mut(){
            if f.now>p.sent&&f.stamp.tick==f.now&&f.native_line(p.kind.scope())==Line::Ready(p.ty){p.paid=true;}
        }
    }

    pub(super) fn retry_due(&self,scope:CommandScope,now:Tick)->bool {
        self.lane_retry.get(&scope).is_none_or(|&until|now>=until)
    }

    pub(super) fn tracks_unpaid(&self, scope: CommandScope, ty: i64) -> bool {
        self.purchases_by_lane.get(&scope).is_some_and(|p| p.ty == ty && !p.paid && !p.taken)
    }

    fn observe_mix(&mut self, f: &HostSnapshot, roster: Option<&Roster>) {
        let now=f.now;
        use crate::ra2::composition::{MATCHUP_TERM, matchup_mix};
        // A prior sample remains a smoothing anchor for the next timely
        // review, but current_mix never uses stale advice for a purchase.
        if self.mix.is_some_and(|(at,_)| now < at || now-at > MATCHUP_TERM*2) { self.mix=None; }
        let Some(r)=roster else{return;};
        let Some(frame)=r.matchup.as_ref().filter(|s|s.observed_at==now) else{return;};
        let legal=r.choices.iter().copied().filter(|c|c.kind.producer(f).is_some()).collect::<Vec<_>>();
        let Some(wanted)=matchup_mix(frame,&legal) else{return;};
        if self.mix.is_some_and(|(at,_)|at==now){return;}
        let old=self.mix.map_or(wanted.0,|(_,old)|old.0);
        let floor=wanted.0.clamp(old.saturating_sub(5),old.saturating_add(5));
        self.mix=Some((now,(floor,floor+15)));
    }

    fn current_mix(&self, now: Tick) -> (usize,usize) {
        self.mix.filter(|(at,_)|now>=*at && now-*at<crate::ra2::composition::MATCHUP_TERM)
            .map_or((40,55),|(_,m)|m)
    }

    pub(super) fn has_lane(&self, scope: CommandScope) -> bool {
        self.purchases_by_lane.contains_key(&scope)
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
        if f.autonomous { self.service.observe_mix(f, d.roster.as_ref()); }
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
        for scope in [CommandScope::Vehicle, CommandScope::Infantry,
            CommandScope::Naval, CommandScope::Aircraft] {
            let Some(mut p) = self.service.purchases_by_lane.remove(&scope) else {
                continue;
            };
            let line = d.line(f, p.kind);
            let mut valid =
                f.assets.iter().any(|a| {
                    a.ready && a.id == p.source.id && a.ty == p.source.ty && a.cell == p.source.cell
                }) && self
                    .l2
                    .permits(p.task, p.source.id, Domain::Production, &f.auth, f.now);
            // The identity ledger covers all own objects, including aircraft
            // and ships not admitted to the ground-combat roster.
            let arrived = f.unique_delivery(p.ty,&p.before,p.sent);
            let action = if p.taken {
                Order::Collect(p.ty, p.kind)
            } else {
                Order::Train(p.ty, p.kind)
            };
            if (f.autonomous || valid) && line == Line::Empty && arrived
                && self.gateway.effect(scope,p.task,&action,f.now) {
                // This is an observed house effect, not proof of causal credit.
                if valid { self.l2.observe(p.task, Evidence::Satisfied, f.now); }
                else { self.l2.cancel(p.task); }
                settled = true;
                continue;
            }
            if line == Line::Ready(p.ty) && !p.taken && f.autonomous && f.now>p.sent && f.stamp.tick==f.now {
                p.paid = true;
                if self.gateway.pending(scope)&&!self.gateway.effect(scope,p.task,&action,f.now){
                    self.service.purchases_by_lane.insert(scope,p);continue;
                }
                if !valid {
                    self.l2.cancel(p.task);
                    if let Some(source) = p.kind.producer(f) {
                        if let Ok(task) = self.l2.assign(TaskSpec {
                            actor: source.id, domain: Domain::Production,
                            goal: Order::Collect(p.ty, p.kind),
                            claims: vec![Resource::Shared(p.kind.line().into())],
                            deadline: f.now.saturating_add(3600), no_progress_limit: 3600,
                        }, &f.auth, f.now) {
                            p.source = source;
                            p.task = task;
                            valid = true;
                        }
                    }
                }
            }
            if valid && line == Line::Ready(p.ty) && !p.taken && f.now>p.sent && f.stamp.tick==f.now {
                if self.gateway.pending(scope)&&!self.gateway.effect(scope,p.task,&action,f.now){
                    self.service.purchases_by_lane.insert(scope,p);continue;
                }
                // Keep the previous paid record if the native Collect was
                // refused synchronously. Only acceptance changes the attempt
                // baseline; a delayed hint never authorizes another Collect.
                let (task,collect)=(p.task,Order::Collect(p.ty,p.kind));
                let result=self.issue_service(f,task,collect,sink);
                p.paid=true;
                if result==Report::Submitted{
                    p.before=f.own_handles.iter().copied().collect();
                    p.sent=f.now;
                    p.taken=true;
                }
                self.service.purchases_by_lane.insert(scope,p);
                if f.autonomous&&matches!(result,Report::Stopped(_))&&!self.gateway.pending(scope){return Report::Waiting;}
                return result;
            }
            let waiting = match line {
                Line::Empty => f.now.saturating_sub(p.sent) < 180,
                Line::Busy(ty) => !p.taken && ty == p.ty,
                Line::Ready(ty) => ty == p.ty && f.now.saturating_sub(p.sent) < 180,
                Line::Contested | Line::OpaqueDebt => false,
            };
            if valid && waiting {
                self.service.purchases_by_lane.insert(scope, p);
            } else if f.autonomous {
                // Unknown native effects cannot be cleared by a clock. Keep
                // the obligation and scope, but let unrelated categories run.
                self.gateway.time_out(scope);
                if !valid { self.l2.cancel(p.task); }
                self.service.purchases_by_lane.insert(scope, p);
            } else {
                self.gateway.time_out(scope);
                self.l2.cancel(p.task);
                if !p.paid && !p.taken {
                    self.recovered.record(scope, p.ty, p.cost, p.sent);
                }
                return Report::Stopped("mobile production changed or timed out");
            }
        }
        // Native mobile delivery is separate from strategic purchasing.
        // Only an exclusively autonomous seat may adopt an already paid
        // aircraft/ship. Never seize player work or an unresolved old attempt.
        if f.autonomous {
            for kind in [Product::Miner, Product::Armor, Product::Maker, Product::Infantry, Product::Naval, Product::Aircraft] {
                let scope = kind.scope();
                if self.service.purchases_by_lane.contains_key(&scope)
                    || self.recovered.unresolved(scope) { continue; }
                let Line::Ready(ty) = d.line(f, kind) else { continue; };
                if f.stamp.tick!=f.now||f.own_pages==0{continue;}
                let old = self.gateway.pending_attempt(scope).map(|a| (a.task, a.action, a.tick));
                let recovering = old.is_some_and(|(_, action, sent)|
                    action == Order::Train(ty, kind) && f.now > sent);
                if old.is_some() && !recovering { continue; }
                let classified = d.roster.as_ref().is_some_and(|r| r.native_products.contains(&(ty,kind)));
                if !recovering && !classified && !matches!(kind, Product::Naval | Product::Aircraft) { continue; }
                let Some(source) = kind.producer(f) else { continue; };
                let goal = Order::Collect(ty, kind);
                let Ok(task) = self.l2.assign(TaskSpec {
                    actor: source.id, domain: Domain::Production, goal,
                    claims: vec![Resource::Shared(kind.line().into())],
                    deadline: f.now.saturating_add(3600), no_progress_limit: 3600,
                }, &f.auth, f.now) else { continue; };
                if let Some((old_task, action, _)) = old {
                    if !self.gateway.effect(scope, old_task, &action, f.now) {
                        self.l2.cancel(task);
                        continue;
                    }
                }
                let result = self.issue_service(f, task, goal, sink);
                if result == Report::Submitted {
                    self.service.purchases_by_lane.insert(scope, Purchase {
                        before: f.own_handles.iter().copied().collect(),
                        cost: 0, kind, task, source, ty, sent: f.now, taken: true, paid: true,
                    });
                    return result;
                }
                if recovering {
                    // A rejected Collect did not consume the paid product;
                    // retain a fresh lease and retry after the Gateway interval.
                    self.service.purchases_by_lane.insert(scope, Purchase {
                        before: f.own_handles.iter().copied().collect(),
                        cost: 0, kind, task, source, ty, sent: f.now, taken: false, paid: true,
                    });
                    return Report::Waiting;
                }
                self.l2.cancel(task);
            }
        }
        if active(Role::Building(Item::Refinery)).next().is_none() {
            return Report::Waiting;
        }
        // Last-miner recovery is mandatory. Extra trucks use the existing
        // ore target when positive evidence warrants it; an incomplete
        // survey is not evidence that the previous opening floor is too high.
        let bays = active(Role::Building(Item::Refinery)).count();
        let fallback = bays.saturating_mul(2);
        let target = self.ore_evidence(f).map_or(fallback, |s| {
            s.targets(bays).harvesters.max(fallback)
        });
        // Keep two miners globally for the existing regional-ore expansion
        // proof, plus one per operating bay. The last-miner branch below
        // remains independent of this optional long-game ceiling.
        let target=if self.conserve_extra_miner(f){target.min(bays.max(2))}else{target};
        if (miners().next().is_none()
            || f.autonomous && miners().count() < target && f.cash >= 2500)
            && self.service.retry_due(CommandScope::Vehicle, f.now)
            && !self.service.has_lane(CommandScope::Vehicle)
            && !self.spending_quarantined(f)
            && (f.autonomous || !self.service.purchase_pending())
            && (f.autonomous || self.service.purchases < 2)
            && !self.gateway.pending(CommandScope::Vehicle)
            && d.vehicle == Line::Empty
            && (f.autonomous || f.line == Line::Empty && self.idle())
            && let Some((ty, cost)) = d.truck
            && cost > 0 && cost <= f.cash.saturating_sub(self.committed())
                .saturating_sub(if miners().next().is_none(){0}else{self.yard_hold})
            && let Some(a) = Product::Miner.producer(f)
        {
            self.service.purchases = self.service.purchases.saturating_add(1);
            return self.purchase(f, a, ty, cost, Product::Miner, sink);
        }
        if f.autonomous&&self.recover_miner(f,d,sink)==Report::Submitted{return Report::Submitted;}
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
        // Mandatory miner recovery and live harvest dispatch precede
        // auxiliary production. Fresh maritime demand or initial air cover
        // may then outrank another ground purchase, using the same wallet.
        if f.autonomous && let Some(kind)=self.side_priority(f)
            && let Some((a,ty,cost))=self.choose_aux(f,kind)
        {
            return self.purchase(f,a,ty,cost,kind,sink);
        }
        // M09: expansion purchase follows ore recovery and necessary harvest
        // dispatch, before ordinary discretionary ground fill. It has its
        // own product identity but NOT a new native vehicle queue.
        if f.autonomous && let Some((source,q))=self.choose_maker(f,d){
            let result=self.purchase(f,source,q.ty,q.cost,Product::Maker,sink);
            if result==Report::Submitted{self.expansion_ordered(q,f);}
            return result;
        }
        // Optional objective-bound engineer/spy quote uses exactly the
        // existing Infantry lane, cash commitment and Ready collection.
        if f.autonomous && miners().next().is_some()
            && let Some((a,ty,cost))=self.choose_specialist(f,d){
            return self.purchase(f,a,ty,cost,Product::Infantry,sink);
        }
        if (f.autonomous || self.idle())
            && !self.spending_quarantined(f)
            && (f.autonomous || !self.service.purchase_pending())
            && miners().next().is_some()
            && (f.autonomous || super::BUILD_PLAN_STEPS
                .iter()
                .take(4)
                .all(|s| active(Role::Building(s.item)).next().is_some()))
            && active(Role::Yard).next().is_some()
            && let Some(roster) = &d.roster
        {
            let committed=self.committed().saturating_add(self.yard_hold).saturating_add(if self.strategy.recovery_spending(){0}else{self.cash_cushion(f)});
            let selected=if f.autonomous {
                roster.plan(f,d,&self.gateway,committed,
                    self.service.current_mix(f.now),
                    f.now>=self.service.matchup_after && self.yard_hold==0
                        && !self.strategy.recovering_income() && !self.strategy.field_operation(),
                    |kind| !self.service.has_lane(kind.scope()) && self.service.retry_due(kind.scope(),f.now)
                        && kind.producer(f).is_some_and(|a|self.l2.holder(&Resource::Actor(a.id)).is_none()))
            } else {roster.next(f,d,&self.gateway,committed).map(|(a,c)|(a,c,false))};
            if let Some((a,c,counter))=selected {
                let result=self.purchase(f,a,c.ty,c.cost,c.kind,sink);
                if counter && result==Report::Submitted {
                    self.service.matchup_after=f.now.saturating_add(crate::ra2::composition::MATCHUP_TERM);
                }
                return result;
            }
        }
        // If the regular land strips could not start a product, independently
        // try the auxiliary strips. Service still sends at most one new
        // mobile purchase per callback; paid deliveries remain higher priority.
        if f.autonomous {
            for kind in [Product::Naval,Product::Aircraft] {
                if let Some((a,ty,cost))=self.choose_aux(f,kind){
                    return self.purchase(f,a,ty,cost,kind,sink);
                }
            }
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
        // Never replace an unresolved local financial obligation, even if
        // the native line and the Gateway cooldown appear empty.
        if cost<=0 || self.service.has_lane(kind.scope()) || !self.service.retry_due(kind.scope(),f.now) {
            return Report::Waiting;
        }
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
            return if f.autonomous { Report::Waiting } else { Report::Stopped("production lease unavailable") };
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
                    paid: false,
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
                if let Order::Train(_,kind)=action {
                    self.service.lane_retry.insert(kind.scope(),f.now.saturating_add(90));
                }
                Report::Waiting
            }
            _ => Report::Stopped("service refused"),
        }
    }
}
