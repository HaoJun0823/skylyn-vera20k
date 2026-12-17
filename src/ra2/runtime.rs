//! Runtime policy for the single visible house construction queue.
//! This session is exclusive with the manual movement controller.
pub mod front;
pub mod reinforce;
pub mod service;
use super::CellKey;
use super::l0::plan_policy::{BUILD_PLAN_STEPS, BuildPlanItem as Item};
use crate::core::*;
use reinforce::Product;

pub use super::l0::opening::Role;
#[derive(Clone, Copy, Debug)]
pub struct Asset {
    pub id: ActorId,
    pub ty: i64,
    pub role: Role,
    pub cell: CellKey,
    pub ready: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Offer {
    pub item: Item,
    pub product: i64,
    pub cost: i64,
    pub power: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Empty,
    Busy(i64),
    Ready(i64),
    Contested,
}
pub struct HostSnapshot {
    pub stamp: crate::core::snapshot::SnapshotStamp,
    pub own_handles: Vec<i64>,
    pub own_pages: u16,
    pub autonomous: bool,
    pub power: Option<i64>,
    pub now: Tick,
    pub auth: Authority,
    pub assets: Vec<Asset>,
    pub offers: Vec<Offer>,
    pub cash: i64,
    pub line: Line,
    pub site: Option<CellKey>,
    pub front: Option<front::Front>,
    pub district: Option<service::District>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Scout {
        ty: i64,
        cell: CellKey,
    },
    FallBack {
        ty: i64,
        post: front::rotation::Post,
    },
    Attack {
        ty: i64,
        goal: front::Contact,
    },
    Advance {
        ty: i64,
        goal: front::Contact,
    },
    Deploy {
        from: i64,
        into: i64,
        at: CellKey,
    },
    Queue(i64),
    Train(i64, Product),
    Collect(i64, Product),
    Harvest {
        ty: i64,
        cell: CellKey,
    },
    Place(i64, CellKey),
}
impl Order {
    fn scope(self, actor: ActorId) -> Option<CommandScope> {
        match self {
            Self::Deploy { .. } => Some(CommandScope::Deployment(actor.native)),
            Self::Queue(_) | Self::Place(..) => Some(CommandScope::Building),
            Self::Train(_, Product::Infantry) | Self::Collect(_, Product::Infantry) => {
                Some(CommandScope::Infantry)
            }
            Self::Train(..) | Self::Collect(..) => Some(CommandScope::Vehicle),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    Waiting,
    Submitted,
    Observed,
    Complete,
    Stopped(&'static str),
}
#[derive(Clone, Copy)]
struct Job {
    prior: usize,
    cost: i64,
    id: TaskId,
    source: Asset,
    command: Order,
    sent: Tick,
}
pub struct Runtime {
    strategy: super::l0::strategy_policy::Director,
    income: super::l0::finance::IncomeMeter,
    earned: i32,
    wallet: Option<i64>,
    last_combat: Option<(Tick, usize, usize)>,
    director: front::Director,
    service: service::Service,
    l2: Coordinator<Order>,
    gateway: Gateway<Order>,
    job: Option<Job>,
    started: Tick,
    grant: u64,
    session: u64,
    last: Option<Tick>,
    terminal: Option<Report>,
}
impl Runtime {
    pub fn receipt(&mut self, receipt: NativeReceipt) -> bool {
        self.gateway.receipt(receipt, |actor, action, event| {
            let (code, subject, other, cell, product) = match *action {
                Order::Deploy { .. } => (6, actor.native, 0, 0, None),
                Order::Queue(ty) | Order::Train(ty, _) => (9, 0, 0, 0, Some(ty as i32)),
                Order::Place(ty, c) => (12, 0, 0, c.0, Some(ty as i32)),
                Order::Collect(..) => return false, // No stable category signature in the event.
                Order::Harvest { cell, .. } => (26, actor.native, 0, cell.0, None),
                Order::Attack { goal, .. } => (3, actor.native, goal.target, 0, None),
                Order::Scout { cell, .. } => (4, actor.native, 0, cell.0, None),
                Order::Advance { goal, .. } => (4, actor.native, 0, goal.cell.0, None),
                Order::FallBack { post, .. } => (0, actor.native, 0, post.cell.0, None),
            };
            event.code == code
                && event.subject == subject
                && event.other == other
                && event.cell == cell
                && product.is_none_or(|ty| event.result.is_err() && event.type_id == ty)
        })
    }

    pub fn take_pending_orders(&mut self) -> Gateway<Order> {
        let mut gateway = std::mem::replace(&mut self.gateway, Gateway::new(1));
        gateway.retain_unresolved();
        gateway
    }

    pub fn restore_pending_orders(&mut self, gateway: Gateway<Order>) {
        self.gateway = gateway;
    }
    pub fn new(now: Tick, session: u64, grant: u64) -> Self {
        Self {
            strategy: Default::default(),
            income: Default::default(),
            earned: 0,
            wallet: None,
            last_combat: None,
            director: Default::default(),
            service: Default::default(),
            l2: Coordinator::default(),
            gateway: Gateway::new(1),
            job: None,
            started: now,
            grant,
            session,
            last: None,
            terminal: None,
        }
    }
    fn submit_order(
        &mut self,
        p: Proposal<Order>,
        f: &HostSnapshot,
        sink: &mut impl CommandSink<Order>,
    ) -> Submit {
        match p.action.scope(p.actor) {
            Some(scope) => self
                .gateway
                .submit_guarded(scope, &self.l2, &f.auth, f.now, p, sink),
            None => self.gateway.submit(&self.l2, &f.auth, f.now, p, sink),
        }
    }

    pub fn committed(&self) -> i64 {
        self.job
            .filter(|j| matches!(j.command, Order::Queue(_)))
            .map_or(0, |j| j.cost)
            .saturating_add(self.service.reserved())
    }

    pub fn needs_offers(&self, assets: &[Asset]) -> bool {
        self.idle()
            && !self.service.purchase_pending()
            && BUILD_PLAN_STEPS
                .iter()
                .take(4)
                .any(|s| !assets.iter().any(|a| a.role == Role::Building(s.item)))
    }
    pub fn idle(&self) -> bool {
        self.job.is_none()
    }
    pub fn placing(&self) -> Option<(ActorId, i64)> {
        let j = self.job?;
        if let Order::Queue(ty) = j.command {
            Some((j.source.id, ty))
        } else {
            None
        }
    }
    pub fn advance(&mut self, f: &HostSnapshot, sink: &mut impl CommandSink<Order>) -> Report {
        if let Some(result) = self.terminal {
            return result;
        }
        if self.last == Some(f.now) && self.grant == f.auth.epoch {
            return Report::Waiting;
        }
        if self.last.is_none_or(|at| at / 300 != f.now / 300) {
            self.l2.prune_finished(f.now);
            self.gateway.prune(f.now);
        }
        if let Some(previous) = self.wallet.replace(f.cash) {
            self.earned = self
                .earned
                .saturating_add(f.cash.saturating_sub(previous).clamp(0, i32::MAX as i64) as i32);
        }
        self.income.sample(f.now, self.earned);
        let count = |role| {
            f.assets
                .iter()
                .filter(|a| a.role == role && a.ready)
                .count()
        };
        if let Some(front) = &f.front {
            let raids = front
                .contacts
                .iter()
                .filter(|c| {
                    front.bases.iter().any(|&xy| {
                        super::l0::site_risk::cell_distance(xy, c.xy)
                            <= super::l0::strategy_policy::BASE_RAID_CELLS
                    })
                })
                .count();
            if front.complete || raids > 0 {
                self.last_combat = Some((f.now, front.units.len(), raids));
            }
        }
        let (_, army, raids) = self
            .last_combat
            .filter(|(at, _, _)| f.now.saturating_sub(*at) <= 180)
            .unwrap_or_default();
        self.strategy.observe(
            f.now,
            super::l0::strategy_policy::Signals {
                yards: count(Role::Yard),
                refineries: count(Role::Building(Item::Refinery)),
                harvesters: f.assets.iter().filter(|a| a.role == Role::Truck).count(),
                yard_makers: f
                    .assets
                    .iter()
                    .filter(|a| matches!(a.role, Role::Maker(_)))
                    .count(),
                raiders_visible: raids,
                core_at_risk: raids > 0,
                attack_members: army,
                fighters: army,
                fighting_points: army as i32,
                credits: f.cash.clamp(0, i32::MAX as i64) as i32,
                income_per_minute: self.income.per_minute(f.now),
                ..Default::default()
            },
        );
        let result = self.step(f, sink);
        let result = match (&f.district, result) {
            (Some(d), Report::Waiting | Report::Complete) => self.service(f, d, sink),
            _ => result,
        };
        let result = if let Some(front) = &f.front
            && !matches!(result, Report::Stopped(_) | Report::Complete)
        {
            let response = self.respond(
                f,
                front,
                matches!(result, Report::Waiting | Report::Observed),
                sink,
            );
            if response == Report::Waiting {
                result
            } else {
                response
            }
        } else {
            result
        };
        if matches!(result, Report::Stopped(_) | Report::Complete) {
            if let Some(j) = self.job.take() {
                if let Some(scope) = j.command.scope(j.source.id) {
                    self.gateway.time_out(scope);
                }
                self.l2.cancel(j.id);
            }
            self.time_out_purchase();
            for task in self.l2.open_ids() {
                self.l2.cancel(task);
            }
            self.terminal = Some(result);
        }
        result
    }
    fn step(&mut self, f: &HostSnapshot, sink: &mut impl CommandSink<Order>) -> Report {
        if f.auth.epoch != self.grant
            || f.now < self.started
            || f.assets.iter().any(|a| a.id.session != self.session)
            || self.last.is_some_and(|t| f.now < t)
        {
            return Report::Stopped("authorization changed");
        }
        if self.last == Some(f.now) {
            return Report::Waiting;
        }
        self.last = Some(f.now);
        if f.now == u64::MAX {
            return Report::Stopped("opening deadline");
        }
        if let Some(j) = self.job {
            let src = f.assets.iter().find(|a| a.id == j.source.id);
            let unchanged = src.is_some_and(|a| a.ty == j.source.ty && a.cell == j.source.cell);
            let elapsed = f.now - j.sent;
            match j.command {
                Order::FallBack { .. }
                | Order::Attack { .. }
                | Order::Scout { .. }
                | Order::Advance { .. }
                | Order::Train(..)
                | Order::Collect(..)
                | Order::Harvest { .. } => {
                    return Report::Stopped("unexpected queue");
                }
                Order::Deploy { into, .. } => {
                    // The house gained a yard. Do not transfer the maker's grant or attribute causality.
                    if src.is_none_or(|a| a.ty != j.source.ty)
                        && f.assets
                            .iter()
                            .any(|a| a.ty == into && a.role == Role::Yard && a.ready)
                    {
                        return self.finish(j, f.now);
                    }
                    if src.is_some_and(|a| a.ty == j.source.ty)
                        && (!unchanged || !f.auth.permits(j.source.id, Domain::Forces))
                    {
                        return Report::Stopped("maker released");
                    }
                    if elapsed >= 900 {
                        return Report::Stopped("yard not observed");
                    }
                }
                Order::Queue(ty) | Order::Place(ty, _) => {
                    if !unchanged
                        || !src.is_some_and(|a| a.ready && a.role == Role::Yard)
                        || f.assets.iter().filter(|a| a.role == Role::Yard).count() != 1
                        || !self
                            .l2
                            .permits(j.id, j.source.id, Domain::Production, &f.auth, f.now)
                    {
                        return Report::Stopped("construction authority lost or expired");
                    }
                    if matches!(j.command, Order::Place(..)) {
                        if f.line == Line::Empty
                            && f.assets.iter().filter(|a| a.ty == ty && a.ready).count() > j.prior
                        {
                            return self.finish(j, f.now);
                        }
                        if elapsed >= 600 {
                            return Report::Stopped("placement unconfirmed");
                        }
                    }
                    match f.line {
                        Line::Empty if elapsed < 120 || matches!(j.command, Order::Place(..)) => {}
                        Line::Busy(t) if t == ty && matches!(j.command, Order::Queue(_)) => {}
                        Line::Ready(t) if t == ty => {
                            if matches!(j.command, Order::Queue(_))
                                && let Some(site) = f.site
                            {
                                self.gateway.effect(
                                    CommandScope::Building,
                                    j.id,
                                    &j.command,
                                    f.now,
                                );
                                return self.send(
                                    Job {
                                        command: Order::Place(ty, site),
                                        sent: f.now,
                                        ..j
                                    },
                                    f,
                                    sink,
                                );
                            }
                        }
                        _ => return Report::Stopped("building queue changed"),
                    }
                }
            }
            return Report::Waiting;
        }
        if !f.autonomous && self.service.purchase_pending() {
            return Report::Waiting;
        }
        if self.gateway.pending(CommandScope::Building) {
            return Report::Complete;
        }
        if f.line != Line::Empty {
            return Report::Stopped("existing queue reserved for player");
        }
        let mut yards = f.assets.iter().filter(|a| a.role == Role::Yard);
        let (source, domain, command) = if let Some(yard) = yards.next() {
            if yards.next().is_some() {
                return Report::Stopped("multiple yards require explicit assignment");
            }
            if !yard.ready {
                return Report::Waiting;
            }
            // L1 uses the original first four unconditional opening steps.
            let basic = BUILD_PLAN_STEPS
                .iter()
                .take(4)
                .map(|s| s.item)
                .find(|&item| {
                    !f.assets
                        .iter()
                        .any(|a| a.role == Role::Building(item) && a.ready)
                });
            let extra = if f.autonomous
                && basic.is_none()
                && !self.strategy.under_attack_now()
                && f.cash >= 3500
            {
                let power = f.power.unwrap_or(0);
                let n = |i| {
                    f.assets
                        .iter()
                        .filter(|a| a.role == Role::Building(i))
                        .count()
                };
                // Additional unload capacity only after the existing bays have workers.
                let bays = n(Item::Refinery);
                let trucks = f.assets.iter().filter(|a| a.role == Role::Truck).count();
                let growing = bays < 5
                    && trucks >= bays * 2
                    && f.cash >= 4200
                    && self
                        .income
                        .per_minute(f.now)
                        .is_some_and(|rate| rate >= 900);
                let need = if power < 50 && n(Item::Power) < 8 {
                    Some(Item::Power)
                } else if bays < 2 || growing {
                    Some(Item::Refinery)
                } else {
                    [Item::Radar, Item::Tech].into_iter().find(|&i| {
                        n(i) == 0
                            && self.strategy.permits_build(i)
                            && f.offers.iter().any(|o| o.item == i)
                    })
                };
                need.filter(|&i| {
                    f.offers
                        .iter()
                        .any(|o| o.item == i && o.cost + 2000 <= f.cash)
                })
            } else {
                None
            };
            let Some(item) = basic.or(extra) else {
                return Report::Complete;
            };
            if extra.is_none() && f.assets.iter().any(|a| a.role == Role::Building(item)) {
                return Report::Waiting;
            }
            let Some(offer) = f
                .offers
                .iter()
                .filter(|o| {
                    o.item == item
                        && o.cost > 0
                        && o.cost <= f.cash.saturating_sub(self.service.reserved())
                })
                .min_by_key(|o| (o.cost, std::cmp::Reverse(o.power), o.product))
            else {
                return Report::Waiting;
            };
            (*yard, Domain::Production, Order::Queue(offer.product))
        } else {
            let Some((maker, into)) = f
                .assets
                .iter()
                .filter_map(|a| match a.role {
                    Role::Maker(t)
                        if a.ready
                            && f.auth.permits(a.id, Domain::Forces)
                            && !self.gateway.pending(CommandScope::Deployment(a.id.native)) =>
                    {
                        Some((*a, t))
                    }
                    _ => None,
                })
                .min_by_key(|(a, _)| a.id)
            else {
                return Report::Waiting;
            };
            (
                maker,
                Domain::Forces,
                Order::Deploy {
                    from: maker.ty,
                    into,
                    at: maker.cell,
                },
            )
        };
        let claims = if domain == Domain::Production {
            vec![Resource::Shared("house.building".into())]
        } else {
            vec![]
        };
        let spec = TaskSpec {
            actor: source.id,
            domain,
            goal: command,
            claims,
            deadline: f.now.saturating_add(3600),
            no_progress_limit: 3600,
        };
        let Ok(id) = self.l2.assign(spec, &f.auth, f.now) else {
            return Report::Stopped("asset outside grant");
        };
        self.send(
            Job {
                cost: match command {
                    Order::Queue(ty) => f
                        .offers
                        .iter()
                        .find(|o| o.product == ty)
                        .map_or(0, |o| o.cost),
                    _ => 0,
                },
                prior: if let Order::Queue(t) = command {
                    f.assets.iter().filter(|a| a.ty == t && a.ready).count()
                } else {
                    0
                },
                id,
                source,
                command,
                sent: f.now,
            },
            f,
            sink,
        )
    }
    fn finish(&mut self, j: Job, now: Tick) -> Report {
        if let Some(scope) = j.command.scope(j.source.id) {
            self.gateway.effect(scope, j.id, &j.command, now);
        }
        self.l2.observe(j.id, Evidence::Satisfied, now);
        self.job = None;
        Report::Observed
    }
    fn send(&mut self, j: Job, f: &HostSnapshot, sink: &mut impl CommandSink<Order>) -> Report {
        let Some(t) = self.l2.task(j.id) else {
            return Report::Stopped("lost task");
        };
        let proposal = Proposal {
            actor: j.source.id,
            domain: t.spec.domain,
            revision: t.revision,
            task: j.id,
            action: j.command,
        };
        self.job = Some(j);
        match self.submit_order(proposal, f, sink) {
            Submit::Submitted => Report::Submitted,
            _ => Report::Stopped("command rejected; inspect before rearming"),
        }
    }
}
