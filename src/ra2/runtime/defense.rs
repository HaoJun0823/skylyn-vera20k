//! Native Defense strip lifecycle. Exclusive Bot only. No purchase or place
//! is retried on a receipt hint; the native line and census provide effects.
use super::{Asset, HostSnapshot, Job, Line, Offer, Order, Report, Role, Runtime};
use crate::core::*;
use crate::ra2::{CellKey, l0::{defense as policy, plan_policy::BuildPlanItem as Item}};

#[derive(Clone, Copy, Debug)]
pub struct Quote {
    pub offer: Offer,
    pub site: CellKey,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub ready_site: Option<CellKey>,
    pub observed_air: Option<usize>,
    /// None when the native census/rule projection was incomplete.
    pub counts: Option<Counts>,
    pub air: Option<Quote>,
    pub ground: Option<Quote>,
    pub ring: Option<Quote>,
    /// Positive grid evidence; the SDK does not expose blackout state itself.
    pub grid: Option<Grid>,
}
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub output:i32,
    pub drain:i32,
    pub live_drain:i32,
}
impl Grid {
    pub fn breaks_reserve(self,power:i64)->bool {
        if power>=0 { return false; }
        let draw=power.saturating_neg().min(i32::MAX as i64) as i32;
        crate::ra2::l0::finance::projected_power_shortfall(self.output,self.drain.saturating_add(draw))
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub ring: usize,
    pub air: usize,
    pub ground: usize,
    pub plan_count: usize,
}

impl Runtime {
    fn defense_yard(&self, f: &HostSnapshot) -> Option<Asset> {
        f.assets.iter().filter(|a| a.role == Role::Yard && a.ready
            && f.auth.permits(a.id, Domain::Production)
            && self.l2.holder(&Resource::Actor(a.id)).is_none())
            .min_by_key(|a| a.id).copied()
    }

    fn lease_defense(&mut self, f: &HostSnapshot, source: Asset, command: Order) -> Option<TaskId> {
        self.l2.assign(TaskSpec {
            actor: source.id, domain: Domain::Production, goal: command,
            claims: vec![Resource::Shared("house.defense".into())],
            deadline: f.now.saturating_add(3600), no_progress_limit: 3600,
        }, &f.auth, f.now).ok()
    }

    pub(super) fn defense_cost(&self, line: Option<Line>) -> i64 {
        self.defense_job.filter(|j| matches!(j.command, Order::QueueDefense(ty)
            if !j.paid && line != Some(Line::Ready(ty))))
            .map_or(0, |j| j.cost)
    }

    pub(super) fn observe_defense_paid(&mut self, f: &HostSnapshot) {
        if let Some(j) = self.defense_job.as_mut()
            && let Order::QueueDefense(ty) = j.command
            && f.stamp.tick==f.now&&f.now>j.sent&&f.auxiliary.defense == Line::Ready(ty)
        {
            j.paid = true;
        }
    }

    fn send_defense(&mut self, f: &HostSnapshot, j: Job, sink: &mut impl CommandSink<Order>) -> bool {
        let Some(t) = self.l2.task(j.id) else { return false; };
        self.submit_order(Proposal {
            actor:j.source.id, domain:Domain::Production, revision:t.revision,
            task:j.id, action:j.command,
        }, f, sink) == Submit::Submitted
    }

    pub(super) fn defense_step(&mut self, f: &HostSnapshot, sink: &mut impl CommandSink<Order>) -> Report {
        let line = f.auxiliary.defense;
        let scope = CommandScope::Defense;
        if self.settle_placement(scope,f){return Report::Observed;}
        let count = |ty| f.assets.iter().filter(|a| a.ty == ty && a.ready).count();
        if let Some(mut j) = self.defense_job {
            match j.command {
                Order::PlaceDefense(..) => {
                    // Same exact-site evidence as standard construction.
                    if f.now.saturating_sub(j.sent)>=600{
                        self.gateway.time_out(scope);
                        self.l2.cancel(j.id);
                    }
                    return Report::Waiting;
                }
                Order::QueueDefense(ty) if line == Line::Busy(ty) && f.now > j.sent => {
                    self.gateway.effect(scope,j.id,&j.command,f.now);
                    self.l2.cancel(j.id);
                    // Retain the unpaid quote and lane ownership in policy,
                    // while allowing the other strip to use the yard actor.
                }
                Order::QueueDefense(ty) if line == Line::Ready(ty) && f.now>j.sent && f.stamp.tick==f.now => {
                    j.paid = true;
                    self.gateway.effect(scope, j.id, &j.command, f.now);
                    let valid = f.assets.iter().any(|a| a.id == j.source.id && a.ty == j.source.ty
                        && a.cell == j.source.cell && a.role == Role::Yard && a.ready)
                        && self.l2.permits(j.id,j.source.id,Domain::Production,&f.auth,f.now);
                    if !valid {
                        self.l2.cancel(j.id);
                        self.defense_job = Some(j);
                        let Some(yard) = self.defense_yard(f) else { return Report::Waiting; };
                        let Some(id) = self.lease_defense(f,yard,j.command) else { return Report::Waiting; };
                        j = Job { id, source:yard, ..j };
                    }
                    self.defense_job = Some(j);
                    if let Some(site) = f.defense.ready_site {
                        let placed = Job {
                            command:Order::PlaceDefense(ty,site), prior:count(ty),
                            sent:f.now, ..j
                        };
                        if self.send_defense(f,placed,sink) {
                            self.defense_job = Some(placed);
                            return Report::Submitted;
                        }
                    }
                }
                _ => {}
            }
            return Report::Waiting;
        }
        // Restored queue with no quote: keep the global spending quarantine
        // until the matching paid product can be proven. Never adopt an
        // unresolved Place or a contested multi-product strip.
        if let Line::Ready(ty) = line {
            if f.stamp.tick!=f.now||f.own_pages==0{return Report::Waiting;}
            if self.recovered.unresolved(scope) { return Report::Waiting; }
            let action = Order::QueueDefense(ty);
            let old = self.gateway.pending_attempt(scope).map(|a|(a.task,a.action,a.tick));
            if let Some((_, pending, sent)) = old
                && (pending != action || f.now <= sent)
            { return Report::Waiting; }
            let Some(source) = self.defense_yard(f) else { return Report::Waiting; };
            let Some(id) = self.lease_defense(f,source,action) else { return Report::Waiting; };
            if let Some((old_id,_,_)) = old
                && !self.gateway.effect(scope,old_id,&action,f.now)
            {
                self.l2.cancel(id);
                return Report::Waiting;
            }
            self.defense_job = Some(Job { id,source,command:action,prior:count(ty),cost:0,paid:true,sent:f.now });
            return Report::Observed;
        }
        if line != Line::Empty || self.gateway.pending(scope) || self.spending_quarantined(f) {
            return Report::Waiting;
        }
        let Some(c) = f.defense.counts else { return Report::Waiting; };
        let Some(power) = f.power else { return Report::Waiting; };
        let Some(grid) = f.defense.grid else { return Report::Waiting; };
        // Do not price a same-frame Building proposal before its native draw
        // appears in the projection. A later observed Busy can share the yard.
        if self.job.is_some_and(|j|j.sent==f.now && matches!(j.command,Order::Queue(_))) {return Report::Waiting;}
        let n = |role| f.assets.iter().filter(|a| a.ready && a.role==role).count();
        // Opening/mobilization is only partially projected. Require the
        // completed replacement chain and protect the observed vehicle floor.
        if self.approaching_air(f.now)==0 && (n(Role::Building(Item::Barracks)) == 0 || n(Role::Building(Item::Weapons)) == 0) {
            return Report::Waiting;
        }
        let as_i32 = |v:i64| v.clamp(i32::MIN as i64,i32::MAX as i64) as i32;
        let miner = self.last_miner_reserve(f);
        let free = f.cash.saturating_sub(self.committed()).saturating_sub(miner);
        let Some(plan) = policy::parallel_defense_plan(policy::ParallelDefenseFacts {
            approaching_aircraft:self.approaching_air(f.now),
            anti_air_towers:c.air, defensive_ring:c.ring, anti_ground_towers:c.ground,
            refineries:n(Role::Building(Item::Refinery)),
            harvesters:f.assets.iter().filter(|a|a.role==Role::Truck).count(),
            free_credits:as_i32(free), credits:as_i32(f.cash),
            // Wallet deltas do not prove native income.
            income_per_minute:None,
            emergency_spending:self.strategy.emergency_spending(as_i32(power),false),
            director_admits_defense:self.strategy.permits_build(Item::Defense),
            power_short:power<0,
            now:f.now,
            ..Default::default()
        }) else { return Report::Waiting; };
        let specialized = match plan.preferred_need {
            Some(policy::DefenseNeed::AntiAir) => f.defense.air,
            Some(policy::DefenseNeed::AntiGround) => f.defense.ground,
            None => None,
        };
        // Legacy's normal Defense-only plan fallback. The higher-priority
        // remote asset/frontier/fortification paths are not projected yet.
        let ring = f.defense.ring.filter(|q| {
            use crate::ra2::l0::plan_policy::*;
            let refineries=n(Role::Building(Item::Refinery));
            let harvesters=f.assets.iter().filter(|a|a.role==Role::Truck).count();
            let local=self.last_combat.filter(|(at,_,_)|f.now.saturating_sub(*at)<=180)
                .map_or(0,|(_,_,raids)|raids);
            choose_build_plan_step(BuildPlanContext {
                admitted_items:&[Item::Defense],free:as_i32(free),income_rate:None,
                yards:n(Role::Yard),refineries,harvesters,alternate_income:false,
                harvesters_served:false,fighters:0,
                can_replace_units:n(Role::Building(Item::Barracks))>0 && n(Role::Building(Item::Weapons))>0,
                superweapons_enabled:false,local_enemies_near_base:local,
                targets:BuildPlanTargets::default(),
                owned:BuildPlanOwnedCounts{defense:c.plan_count,..Default::default()}
            }, &[ResolvedPlanCandidate{item:Item::Defense,type_id:q.offer.product}], None).is_some()
        });
        let quote = specialized.or(ring);
        let Some(q) = quote else { return Report::Waiting; };
        let floor = f.district.as_ref().and_then(|d|d.roster.as_ref()).and_then(|r|r.reserve);
        let Some(source) = self.defense_yard(f) else { return Report::Waiting; };
        let price = q.offer.cost;
        if q.offer.item != Item::Defense || price <= 0
            || !policy::parallel_defense_request_admitted(policy::DefenseRequestFacts {
                breaks_power_reserve:grid.breaks_reserve(q.offer.power),
                native_buildable:true,producer_available:true,site_legal:true,
                urgent_air:plan.urgent_air,urgent_ground:plan.urgent_ground,
                under_attack:self.strategy.under_attack_now(),
                mobilizing:true,opening_reserve_available:floor.is_some(),
                opening_reserve:as_i32(floor.unwrap_or(0)),
                free_credits:as_i32(f.cash),yard_reserve:as_i32(self.yard_hold),
                committed:as_i32(self.committed().saturating_add(miner)),price:as_i32(price),
                ..Default::default()
            }) { return Report::Waiting; }
        let command = Order::QueueDefense(q.offer.product);
        let Some(id) = self.lease_defense(f,source,command) else { return Report::Waiting; };
        let j = Job {id,source,command,prior:count(q.offer.product),cost:price,paid:false,sent:f.now};
        if self.send_defense(f,j,sink) {
            self.defense_job = Some(j);
            Report::Submitted
        } else {
            self.l2.cancel(id);
            Report::Waiting
        }
    }
}
