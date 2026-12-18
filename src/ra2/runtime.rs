//! Runtime policy for the single visible house construction queue.
//! This session is exclusive with the manual movement controller.
pub mod aux_production;
pub mod defense;
pub mod front;
pub mod mobility;
pub mod specialist;
pub mod theater;
pub mod campaign;
pub mod ability;
pub mod hospital;
pub mod expansion;
pub mod reinforce;
mod recovery;
pub use recovery::{SuspendedProduction,InitialSite};
pub mod service;
pub mod seat;
pub mod economy_ops;
pub mod maintenance;
pub mod ground_ops;
pub mod long_game;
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
    /// Independent radar capability; an aircraft factory may also provide radar.
    pub radar: bool,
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
    /// Native tuple could not be read or was inconsistent without positive work.
    Contested,
    /// Positive queue/ready evidence but no unique attributable product.
    OpaqueDebt,
}
impl Line {
    /// Native Queued is a count, not a boolean. Multiple queued products
    /// cannot be attributed to this runtime's one outstanding purchase.
    pub fn from_native(ty: i64, queued: i64, ready: i64) -> Self {
        match (queued, ready, ty) {
            (0, 0, 0) => Self::Empty,
            (1, 0, t) if t != 0 => Self::Busy(t),
            (1, 1, t) if t != 0 => Self::Ready(t),
            (q, r, _) if q > 0 || r > 0 => Self::OpaqueDebt,
            _ => Self::Contested,
        }
    }
}
/// The three additional native queues. Unknown reads remain contested,
/// never equivalent to an empty queue.
#[derive(Clone, Copy, Debug)]
pub struct AuxiliaryLines {
    pub defense: Line,
    pub naval: Line,
    pub aircraft: Line,
}
impl Default for AuxiliaryLines {
    fn default() -> Self {
        Self { defense: Line::Contested, naval: Line::Contested, aircraft: Line::Contested }
    }
}
pub struct HostSnapshot {
    pub stamp: crate::core::snapshot::SnapshotStamp,
    pub own_handles: Vec<i64>,
    pub own_types: Vec<(ActorId, i64)>,
    pub auxiliary: AuxiliaryLines,
    /// Independent land-strip reads, even when the optional district is absent.
    /// The native Bot always projects this pair; Copilot does not own all strips.
    pub native_land: Option<(Line, Line)>,
    pub defense: defense::Frame,
    pub aux_production: aux_production::Frame,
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
    Regroup {q:long_game::Regroup},
    RegionalSupport {s:theater::Support},
    Ability {q:ability::Quote},
    Hospital {q:hospital::Quote},
    RepairVehicle{q:maintenance::Quote},
    InfantryPose{q:ground_ops::PoseQuote},
    GuardGround{ty:i64,at:CellKey,before:ground_ops::Intent,target:i64,destination:i64},
    EvadeGround{ty:i64,at:CellKey,source:front::Contact,post:front::rotation::Post},
    HospitalApproach {a:hospital::Approach},
    Expansion {a:expansion::Action},
    Mobility { ty:i64,at:CellKey,action:mobility::Action },
    Specialist { who:specialist::Identity,at:CellKey,action:specialist::Action },
    Scout {
        ty: i64,
        cell: CellKey,
    },
    /// Short, witnessed coordinate-only reconnaissance step.
    ReconMove {
        ty: i64,
        at: CellKey,
        goal: front::rotation::Post,
        post: front::rotation::Post,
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
    /// Explicit actor-local attack, based on the current tactical projection.
    Engage {
        ty: i64,
        at: CellKey,
        victim: front::tactical::Victim,
    },
    CombatMove {
        ty: i64,
        at: CellKey,
        victim: front::tactical::Victim,
        post: front::rotation::Post,
        style: front::tactical::Maneuver,
    },
    Deploy {
        from: i64,
        into: i64,
        at: CellKey,
    },
    Queue(i64),
    QueueDefense(i64),
    PlaceDefense(i64, CellKey),
    Train(i64, Product),
    Collect(i64, Product),
    RecoverHarvest{ty:i64,at:CellKey,cell:CellKey},
    Harvest {
        ty: i64,
        cell: CellKey,
    },
    Place(i64, CellKey),
}
impl Order {
    fn scope(self, actor: ActorId) -> Option<CommandScope> {
        match self {
            Self::Ability{..}=>Some(CommandScope::StrategicAbility),
            Self::Hospital{..}=>Some(CommandScope::HospitalService),
            Self::RepairVehicle{..}=>Some(CommandScope::VehicleRepair),
            Self::InfantryPose{..}=>Some(CommandScope::InfantryPose(actor.native)),
            Self::Expansion{a} if a.post.is_none()=>Some(CommandScope::Deployment(a.plot.actor.native)),
            Self::Specialist { action,.. } => action.scope(),
            Self::Deploy { .. } => Some(CommandScope::Deployment(actor.native)),
            Self::Queue(_) | Self::Place(..) => Some(CommandScope::Building),
            Self::QueueDefense(_) | Self::PlaceDefense(..) => Some(CommandScope::Defense),
            Self::Train(_, kind) | Self::Collect(_, kind) => Some(kind.scope()),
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
    paid: bool,
    id: TaskId,
    source: Asset,
    command: Order,
    sent: Tick,
}
#[derive(Clone, Copy)]
struct SavingAppointment {
    item: Item,
    product: i64,
    cost: i64,
    verified: Tick,
}
/// A quote is not a permanent promise when the host stops surveying offers.
const SAVING_QUOTE_TTL: Tick = 300;

pub struct Runtime {
    strategy: super::l0::strategy_policy::Director,
    recovered: recovery::Ledger,
    bay_load: super::l0::investment::ServiceLoad,
    bay_load_bays: Vec<ActorId>,
    last_combat: Option<(Tick, usize, usize)>,
    last_air: Option<(Tick, usize)>,
    ore: Option<service::OreEvidence>,
    director: front::Director,
    service: service::Service,
    economy_ops: economy_ops::State,
    ground_ops: ground_ops::State,
    l2: Coordinator<Order>,
    gateway: Gateway<Order>,
    job: Option<Job>,
    defense_job: Option<Job>,
    aux_state: aux_production::State,
    mobility: mobility::State,
    specialist: specialist::State,
    theater: theater::State,
    campaign: campaign::State,
    long_game: long_game::State,
    ability: ability::State,
    hospital: hospital::State,
    expansion: expansion::State,
    saving: Option<SavingAppointment>,
    yard_hold: i64,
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
                Order::Expansion{a}=>a.post.map_or((6,actor.native,0,0,None),|p|(0,actor.native,0,p.cell.0,None)),
                Order::Hospital{q}=>(25,actor.native,q.facility.id.native,0,None),
                Order::RepairVehicle{q}=>(25,actor.native,q.depot.id.native,0,None),
                Order::InfantryPose{..}=>(20,actor.native,0,0,None),
                Order::GuardGround{..}=>(5,actor.native,0,0,None),
                Order::EvadeGround{post,..}=>(0,actor.native,0,post.cell.0,None),
                Order::HospitalApproach{a}=>(0,actor.native,0,a.q.from.cell.0,None),
                Order::Ability{..}=>return false, // only a launch event and charge transition
                Order::Regroup{q} => (0,actor.native,0,q.post.cell.0,None),
                Order::RegionalSupport{s} => (0,actor.native,0,s.post.cell.0,None),
                Order::Specialist { action,.. } => match action {
                    specialist::Action::Stage{post,..}=>(0,actor.native,0,post.cell.0,None),
                    specialist::Action::Board{carrier,..}=>(25,actor.native,carrier.id.native,0,None),
                    specialist::Action::Unload{..}|specialist::Action::GroupUnload{..}=>(16,actor.native,0,0,None),
                    specialist::Action::GroupBoard{q}=>(if q.site.mode==specialist::group::Mode::Garrison{17}else{25},actor.native,q.site.raw,0,None),
                    specialist::Action::Capture{target}|specialist::Action::Repair{target}|specialist::Action::Infiltrate{target}
                        =>(17,actor.native,target.raw,0,None),
                },
                Order::Mobility { action, .. } => match action {
                    mobility::Action::Fire{target}|mobility::Action::Launch{target,..}=>(3,actor.native,target.id,0,None),
                    mobility::Action::Sail{post,..}|mobility::Action::Ferry{post,..}|mobility::Action::Patrol{post,..}|mobility::Action::Escort{post,..}=>(0,actor.native,0,post.cell.0,None),
                    mobility::Action::Recover{pad}=>(25,actor.native,pad.id.native,0,None),
                },
                Order::Deploy { .. } => (6, actor.native, 0, 0, None),
                Order::Queue(ty) | Order::QueueDefense(ty) | Order::Train(ty, _) => (9, 0, 0, 0, Some(ty as i32)),
                Order::Place(ty, c) | Order::PlaceDefense(ty, c) => (12, 0, 0, c.0, Some(ty as i32)),
                Order::Collect(..) => return false, // No stable category signature in the event.
                Order::Harvest { cell, .. } | Order::RecoverHarvest{cell,..} => (26, actor.native, 0, cell.0, None),
                Order::Attack { goal, .. } => (3, actor.native, goal.target, 0, None),
                Order::Engage { victim, .. } => (3, actor.native, victim.contact.target, 0, None),
                Order::CombatMove { post, .. } | Order::ReconMove { post, .. } => (0, actor.native, 0, post.cell.0, None),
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
            recovered: Default::default(),
            bay_load: Default::default(),
            bay_load_bays: Vec::new(),
            last_combat: None,
            last_air: None,
            ore: None,
            director: Default::default(),
            service: Default::default(),
            economy_ops: Default::default(),
            ground_ops: Default::default(),
            l2: Coordinator::default(),
            gateway: Gateway::new(1),
            job: None,
            defense_job: None,
            aux_state: Default::default(),
            mobility: Default::default(),
            specialist: Default::default(),
            theater: Default::default(),
            campaign: Default::default(),
            long_game: Default::default(),
            ability: Default::default(),
            hospital: Default::default(),
            expansion: Default::default(),
            saving: None,
            yard_hold: 0,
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
            Some(scope) => {
                let (actor,task,action)=(p.actor,p.task,p.action);
                let result=self.gateway.submit_guarded(scope,&self.l2,&f.auth,f.now,p,sink);
                if result==Submit::Submitted{self.recovered.placed(scope,actor,task,action,f);}
                result
            },
            None => self.gateway.submit(&self.l2, &f.auth, f.now, p, sink),
        }
    }

    pub fn committed(&self) -> i64 {
        self.job
            .filter(|j| matches!(j.command, Order::Queue(_)) && !j.paid)
            .map_or(0, |j| j.cost)
            .saturating_add(self.defense_cost(None))
            .saturating_add(self.service.reserved())
            .saturating_add(self.recovered.reserved(None))
            .saturating_add(self.ability.reserved())
    }

    /// Native Ready releases debt before this callback's spending pass, but
    /// never certifies a delivery. The writer and planner see the same bound.
    pub fn committed_for(&self, f: &HostSnapshot) -> i64 {
        self.job.filter(|j| matches!(j.command, Order::Queue(ty)
            if !j.paid && !(f.now>j.sent&&f.stamp.tick==f.now&&f.line==Line::Ready(ty))))
            .map_or(0, |j| j.cost).saturating_add(self.defense_cost(if f.stamp.tick==f.now&&self.defense_job.is_none_or(|j|f.now>j.sent){Some(f.auxiliary.defense)}else{None}))
            .saturating_add(self.service.reserved_for(f))
            .saturating_add(self.recovered.reserved(Some(f)))
            .saturating_add(self.ability.reserved())
    }

    /// A restored Gateway can retain an unpaid native purchase without its
    /// original quote. Unknown debt is not zero. Reconcile paid evidence
    /// before spending again; mining and tactical duties remain independent.
    fn spending_quarantined(&self, f: &HostSnapshot) -> bool {
        let lines = f.production_lines();
        // On the real autonomous host all six strips must be readable.
        // Native positive but unattributable work always blocks new spending.
        if lines.iter().any(|(_, line)| *line == Line::OpaqueDebt
            || (f.autonomous && f.native_land.is_some() && *line == Line::Contested))
            || self.recovered.quarantines(f)
        {
            return true;
        }
        lines.into_iter().any(|(scope, line)| {
            let tracks = |ty| {
                (match scope {
                    CommandScope::Building => self.job.is_some_and(|j| j.command == Order::Queue(ty) && !j.paid),
                    CommandScope::Defense => self.defense_job.is_some_and(|j| j.command == Order::QueueDefense(ty) && !j.paid),
                    _ => self.service.tracks_unpaid(scope, ty),
                }) || self.recovered.matches_busy(scope, line, ty, f.now)
            };
            let unknown_busy = matches!(line, Line::Busy(ty) if !tracks(ty))
                && (f.autonomous || matches!(scope, CommandScope::Building | CommandScope::Defense));
            let unknown_attempt = self.gateway.pending_attempt(scope).is_some_and(|a| {
                let ty = match a.action {
                    Order::Queue(ty) | Order::QueueDefense(ty) | Order::Train(ty, _) => ty,
                    _ => return false,
                };
                // Local jobs retain their own full quote, and recovered
                // obligations are attributable only on matching Busy evidence.
                let local = match scope {
                    CommandScope::Building => self.job.is_some_and(|j| j.command == a.action),
                    CommandScope::Defense => self.defense_job.is_some_and(|j| j.command == a.action),
                    _ => self.service.tracks_unpaid(scope, ty) || self.service.has_lane(scope),
                };
                !local && !self.recovered.matches_busy(scope, line, ty, f.now)
            });
            unknown_busy || unknown_attempt
        })
    }

    fn clear_saving(&mut self) {
        self.saving = None;
        self.yard_hold = 0;
    }

    fn essential_offer(&self, f: &HostSnapshot, item: Item) -> bool {
        (item == Item::Power && f.power.is_some_and(|p| p < 0))
            || BUILD_PLAN_STEPS.iter().take(4).find(|s|
                !f.assets.iter().any(|a| a.role == Role::Building(s.item)))
                .is_some_and(|s| s.item == item)
    }

    fn refresh_saving(&mut self, f: &HostSnapshot) {
        let Some(s) = self.saving else { return; };
        if f.now < s.verified || f.now - s.verified >= SAVING_QUOTE_TTL
            || !self.essential_offer(f, s.item)
            || f.line != Line::Empty
            || !f.assets.iter().any(|a| a.ready && a.role == Role::Yard
                && f.auth.permits(a.id, Domain::Production))
            || f.offers.iter().any(|o| o.product == s.product
                && (o.cost != s.cost || o.item != s.item))
        {
            self.clear_saving();
        }
    }

    /// A currently quoted last miner can restore income independently of the
    /// yard. Protect its affordable purchase (not a speculative reservation).
    fn last_miner_reserve(&self, f: &HostSnapshot) -> i64 {
        if !f.autonomous || f.assets.iter().any(|a| a.role == Role::Truck)
            || !f.assets.iter().any(|a| a.ready && a.role == Role::Building(Item::Refinery))
            || self.service.has_lane(CommandScope::Vehicle)
            || self.gateway.pending(CommandScope::Vehicle)
            || !self.service.retry_due(CommandScope::Vehicle, f.now)
            || f.native_line(CommandScope::Vehicle) != Line::Empty
            || Product::Miner.producer(f).is_none_or(|a| self.l2.holder(&Resource::Actor(a.id)).is_some())
        {
            return 0;
        }
        f.district.as_ref().and_then(|d| d.truck)
            .filter(|(_, cost)| *cost > 0 && *cost <= f.cash.saturating_sub(self.committed()))
            .map_or(0, |(_, cost)| cost)
    }

    pub fn needs_offers(&self, assets: &[Asset]) -> bool {
        self.idle()
            && !self.service.purchase_pending()
            && BUILD_PLAN_STEPS
                .iter()
                .take(4)
                .any(|s| !assets.iter().any(|a| a.role == Role::Building(s.item)))
    }
    pub fn needs_ore_survey(&self, assets: &[Asset], now: Tick) -> bool {
        let bays = service::bay_ids(assets);
        !bays.is_empty() && self.ore.as_ref().is_none_or(|s| {
            s.bays != bays || now.saturating_sub(s.at) >= 300
        })
    }
    fn ore_evidence(&self, f: &HostSnapshot) -> Option<&service::OreEvidence> {
        self.ore.as_ref().filter(|s| {
            f.now >= s.at && f.now - s.at < 300 && s.bays == service::bay_ids(&f.assets)
        })
    }
    pub fn approaching_air(&self, now:Tick) -> usize {
        self.last_air.filter(|(at,_)|now>=*at && now-*at<=180).map_or(0,|(_,n)|n)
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
        #[cfg(all(feature = "migration-trace", not(target_arch = "wasm32")))]
        {
            if crate::core::migration_trace::enabled(f.now) {
                use crate::core::migration_trace::{emit, TraceSink};
                emit(self.session, f.now, "input", format_args!(
                    "cash={} line={:?} auxiliary={:?} defense={:?} aux_production={:?} matchup={:?} assets={:?} offers={:?} epoch={} autonomous={} own_pages={} own_handles={:?}",
                    f.cash, f.line, f.auxiliary, f.defense, f.aux_production,
                    f.district.as_ref().and_then(|d|d.roster.as_ref()).and_then(|r|r.matchup.as_ref()),
                    f.assets, f.offers, f.auth.epoch, f.autonomous, f.own_pages, f.own_handles
                ));
                let mut traced = TraceSink { inner: sink, stream: self.session, tick: f.now };
                let result = self.advance_inner(f, &mut traced);
                emit(self.session, f.now, "report", format_args!(
                    "result={result:?} audit={:?} committed={} campaign={:?} campaign_regions={}", self.gateway.audit(), self.committed(),
                    self.campaign_directive(f.now),self.campaign_regions().len()
                ));
                return result;
            }
        }
        self.advance_inner(f, sink)
    }

    fn advance_inner(&mut self, f: &HostSnapshot, sink: &mut impl CommandSink<Order>) -> Report {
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
        if f.autonomous&&f.auth.epoch==self.grant&&f.now>=self.started
            &&self.last.is_none_or(|at|f.now>=at)&&f.stamp.tick==f.now&&f.own_pages>0
            &&f.assets.iter().all(|a|a.id.session==self.session){
            self.economy_ops.wallet.sample(f.now,f.cash);
            self.economy_ops.observe_miners(f);
        }
        if let Some(s) = f.district.as_ref().and_then(|d| d.ore.as_ref()) {
            if s.at == f.now && s.bays == service::bay_ids(&f.assets) {
                self.ore = Some(s.clone());
            }
        }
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
        if f.autonomous&&f.auth.epoch==self.grant&&f.now>=self.started
            &&self.last.is_none_or(|t|f.now>=t)&&f.assets.iter().all(|a|a.id.session==self.session){
            self.theater.observe(f);
        }
        let force=self.theater.force(f.now);
        let current_points=self.theater.new_points(f.now);
        let alarm=self.theater.alarm(f.now);
        let raids=raids.max(if alarm{1}else{0});
        self.strategy.observe_with_points(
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
                attack_members: if f.autonomous {force.map_or(0,|s|s.attacking)}else{army},
                // The complete own roster is independent of the optional
                // tactical scan. Do not report zero fighters on economy frames.
                fighters: if f.autonomous {force.map_or(0,|s|s.members)} else {army},
                fighting_points: current_points.unwrap_or(0),
                far_ore_stock:f.aux_production.expansion.as_ref().filter(|q|q.valid(f)).map_or(0,|q|q.stock())
                    .max(f.aux_production.expansion_recruit.as_ref().filter(|q|q.valid(f)).map_or(0,|q|q.stock()))
                    .max(f.aux_production.regional.as_ref().filter(|q|q.valid(f)).map_or(0,|q|q.lower_stock)),
                credits: f.cash.clamp(0, i32::MAX as i64) as i32,
                // A net wallet change is not the native earned counter.
                income_per_minute: None,
                ..Default::default()
            },
            if f.autonomous {current_points}else{Some(army as i32)},
        );
        let mut detached_observed=false;
        if f.autonomous && f.auth.epoch == self.grant && f.now >= self.started
            && self.last.is_none_or(|last| f.now >= last)
            && f.assets.iter().all(|a| a.id.session == self.session)
        {
            self.campaign.observe(f,self.strategy.protecting_base()||alarm,self.strategy.rebuilding_force());
            self.observe_long_game(f);
            self.refresh_joint(f);
            self.recovered.observe(f);
            detached_observed=self.observe_repair(f);
            detached_observed|=self.observe_poses(f);
            detached_observed|=self.observe_detached_deliveries(f);
            detached_observed|=self.observe_detached_placements(f);
            self.observe_recruit(f);
            self.refresh_saving(f);
            let bays = service::bay_ids(&f.assets);
            if bays != self.bay_load_bays {
                self.bay_load = Default::default();
                self.bay_load_bays = bays;
            }
            if let Some(waiting) = f.district.as_ref().and_then(|d| d.bay_waiting) {
                self.bay_load.observe(f.now, waiting);
            } else {
                self.bay_load = Default::default();
            }
            self.service.observe_paid(f);
            self.observe_defense_paid(f);
            self.aux_state.observe(f);
            if let Some(n)=f.defense.observed_air { self.last_air=Some((f.now,n)); }
        }
        let result = self.step(f, sink);
        let result=if detached_observed&&result==Report::Waiting{Report::Observed}else{result};
        // Legacy spend: regular construction, then Defense, then mobile fill.
        let result = if f.autonomous && !matches!(result, Report::Stopped(_)) {
            let d = self.defense_step(f,sink);
            match (result,d) {
                (Report::Submitted,_) | (_,Report::Submitted) => Report::Submitted,
                (Report::Observed,_) | (_,Report::Observed) => Report::Observed,
                (prior,_) => prior,
            }
        } else { result };
        // Native v4: build::spend precedes fill_lines, which receives the
        // remaining budget. The existing committed() includes a newly sent
        // yard purchase before service is called.
        let result = match (&f.district, result) {
            (Some(d), prior) if f.autonomous && !matches!(prior, Report::Stopped(_)) => {
                let mobile = self.service(f, d, sink);
                match (prior, mobile) {
                    (_, Report::Stopped(reason)) => Report::Stopped(reason),
                    (Report::Submitted, _) | (_, Report::Submitted) => Report::Submitted,
                    (Report::Observed, _) | (_, Report::Observed) => Report::Observed,
                    _ => Report::Waiting,
                }
            }
            (Some(d), Report::Waiting | Report::Complete) => self.service(f, d, sink),
            _ => result,
        };
        let result = if f.autonomous && result == Report::Complete {
            Report::Waiting
        } else { result };
        let result=if f.autonomous&&matches!(result,Report::Waiting|Report::Observed){
            let repair=self.start_repair(f,sink);
            if repair==Report::Submitted{repair}else{result}
        }else{result};
        let (ability_report,ability_attempted)=if let Some(frame)=&f.aux_production.ability
            &&f.autonomous&&!matches!(result,Report::Stopped(_)|Report::Complete)
        {self.ability_step(f,frame,sink)}else{(Report::Waiting,false)};
        let result=match(result,ability_report){
            (Report::Submitted,_)|(_,Report::Submitted)=>Report::Submitted,
            (Report::Observed,_)|(_,Report::Observed)=>Report::Observed,
            (prior,_)=>prior,
        };
        let (hospital_report,hospital_attempted)=if let Some(frame)=&f.aux_production.hospital
            &&f.autonomous&&!matches!(result,Report::Stopped(_)|Report::Complete)
        {self.hospital_step(f,frame,!ability_attempted,sink)}else{(Report::Waiting,false)};
        let result=match(result,hospital_report){
            (Report::Submitted,_)|(_,Report::Submitted)=>Report::Submitted,
            (Report::Observed,_)|(_,Report::Observed)=>Report::Observed,
            (prior,_)=>prior,
        };
        let ability_attempted=ability_attempted||hospital_attempted;
        let (specialist_report,specialist_attempted)=if let Some(frame)=&f.aux_production.specialists
            && !ability_attempted && f.autonomous && !matches!(result,Report::Stopped(_)|Report::Complete)
        {self.specialist_step(f,frame,sink)}else if let Some(frame)=&f.aux_production.specialists
            &&f.autonomous&&!matches!(result,Report::Stopped(_)|Report::Complete)
        {(self.observe_specialists(f,frame),false)}else{(Report::Waiting,false)};
        let result=match (result,specialist_report){
            (Report::Submitted,_)|(_,Report::Submitted)=>Report::Submitted,
            (Report::Observed,_)|(_,Report::Observed)=>Report::Observed,
            (prior,_)=>prior,
        };
        let specialist_attempted=specialist_attempted||ability_attempted;
        let (theater_report,theater_attempted)=if let Some(frame)=&f.aux_production.theater
            && f.autonomous&&!matches!(result,Report::Stopped(_)|Report::Complete)
        {self.theater_step(f,frame,!specialist_attempted&&f.front.is_none(),sink)}else{(Report::Waiting,false)};
        let result=match(result,theater_report){
            (Report::Submitted,_)|(_,Report::Submitted)=>Report::Submitted,
            (Report::Observed,_)|(_,Report::Observed)=>Report::Observed,
            (prior,_)=>prior,
        };
        let (expansion_report,expansion_attempted)=if f.autonomous&&!matches!(result,Report::Stopped(_)|Report::Complete){
            self.expansion_step(f,!specialist_attempted&&!theater_attempted&&f.front.is_none(),sink)
        }else{(Report::Waiting,false)};
        let result=match(result,expansion_report){
            (Report::Submitted,_)|(_,Report::Submitted)=>Report::Submitted,
            (Report::Observed,_)|(_,Report::Observed)=>Report::Observed,
            (prior,_)=>prior,
        };
        let (regroup_report,regroup_attempted)=if f.autonomous&&!matches!(result,Report::Stopped(_)|Report::Complete){
            self.long_game_step(f,!specialist_attempted&&!theater_attempted&&!expansion_attempted,sink)
        }else{(Report::Waiting,false)};
        let result=match(result,regroup_report){
            (Report::Submitted,_)|(_,Report::Submitted)=>Report::Submitted,
            (Report::Observed,_)|(_,Report::Observed)=>Report::Observed,
            (prior,_)=>prior,
        };
        let theater_attempted=theater_attempted||expansion_attempted||regroup_attempted;
        let (mobility_report,mobility_attempted)=if let Some(operations)=&f.aux_production.operations
            && !specialist_attempted && !theater_attempted && f.autonomous && !matches!(result, Report::Stopped(_) | Report::Complete)
        {self.mobility_step(f,operations,sink)}else if let Some(operations)=&f.aux_production.operations
            &&f.autonomous&&!matches!(result,Report::Stopped(_)|Report::Complete)
        {(self.mobility_observe(f,operations,sink),false)}else{(Report::Waiting,false)};
        let mobility_attempted=mobility_attempted||specialist_attempted||theater_attempted;
        let ground_available = f.autonomous || matches!(result, Report::Waiting | Report::Observed);
        let result=match (result,mobility_report){
            (Report::Submitted,_)|(_,Report::Submitted)=>Report::Submitted,
            (Report::Observed,_)|(_,Report::Observed)=>Report::Observed,
            (prior,_)=>prior,
        };
        let result = if let Some(front) = &f.front
            && !matches!(result, Report::Stopped(_) | Report::Complete)
        {
            let pose=if f.autonomous&&ground_available&&!mobility_attempted{
                self.start_pose(f,sink)
            }else{Report::Waiting};
            let response = self.respond(
                f,front,ground_available && !mobility_attempted && pose!=Report::Submitted,sink,
            );
            let response=if pose==Report::Submitted{pose}else{response};
            // The bounded, non-paying Bot combat pass has independent actor
            // leases and may run alongside production. Preserve submission
            // reporting if only the economic pass submitted a command.
            if response == Report::Waiting || (result == Report::Submitted && response == Report::Observed) {
                result
            } else {
                response
            }
        } else {
            result
        };
        if matches!(result, Report::Stopped(_) | Report::Complete) {
            self.capture_unpaid();
            if let Some(j) = self.job.take() {
                if let Some(scope) = j.command.scope(j.source.id) {
                    self.gateway.time_out(scope);
                }
                self.l2.cancel(j.id);
            }
            if let Some(j) = self.defense_job.take() {
                self.gateway.time_out(CommandScope::Defense);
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
        if self.observe_initial_deployment(f){return Report::Observed;}
        if self.settle_placement(CommandScope::Building,f){return Report::Observed;}
        if let Some(mut j) = self.job {
            // Native Busy of the exact queued type proves the request reached
            // the strip, not that it is paid. In the exclusive Bot seat only,
            // keep the debt/job but release the now idle actor lease. Both
            // house strips may then build using the same yard legitimately.
            if f.autonomous && let Order::Queue(ty) = j.command
                && f.line == Line::Busy(ty) && f.now > j.sent
            {
                self.gateway.effect(CommandScope::Building,j.id,&j.command,f.now);
                self.l2.cancel(j.id);
                return Report::Waiting;
            }
            // A house-wide Ready product remains paid even if its original
            // lease anchor was destroyed or its lease expired. Re-anchor
            // only a known Queue job, never an uncertain accepted Place.
            if f.autonomous && let Order::Queue(ty) = j.command
                && f.line == Line::Ready(ty) && f.now>j.sent && f.stamp.tick==f.now
            {
                j.paid = true;
                self.job = Some(j);
                self.gateway.effect(CommandScope::Building, j.id, &j.command, f.now);
                let valid = f.assets.iter().any(|a| a.id == j.source.id && a.ty == j.source.ty
                    && a.cell == j.source.cell && a.ready && a.role == Role::Yard)
                    && self.l2.permits(j.id, j.source.id, Domain::Production, &f.auth, f.now);
                if !valid {
                    self.l2.cancel(j.id);
                    let Some(yard) = f.assets.iter().filter(|a| a.ready && a.role == Role::Yard
                        && f.auth.permits(a.id, Domain::Production)
                        && self.l2.holder(&Resource::Actor(a.id)).is_none())
                        .min_by_key(|a| (a.id!=j.source.id||a.ty!=j.source.ty||a.cell!=j.source.cell,a.id)).copied()
                    else { return Report::Waiting; };
                    let Ok(id) = self.l2.assign(TaskSpec {
                        actor: yard.id, domain: Domain::Production, goal: j.command,
                        claims: vec![Resource::Shared("house.building".into())],
                        deadline: f.now.saturating_add(3600), no_progress_limit: 3600,
                    }, &f.auth, f.now) else { return Report::Waiting; };
                    j = Job { id, source: yard, ..j };
                    self.job = Some(j);
                }
            }
            let src = f.assets.iter().find(|a| a.id == j.source.id);
            let unchanged = src.is_some_and(|a| a.ty == j.source.ty && a.cell == j.source.cell);
            let elapsed = f.now - j.sent;
            match j.command {
                Order::Expansion{..}
                | Order::Ability{..}
                | Order::Hospital{..} | Order::RepairVehicle{..}
                | Order::InfantryPose{..} | Order::GuardGround{..} | Order::EvadeGround{..}
                | Order::HospitalApproach{..}
                | Order::RegionalSupport { .. } | Order::Regroup{..}
                | Order::Specialist { .. }
                | Order::Mobility { .. }
                | Order::FallBack { .. }
                | Order::Attack { .. }
                | Order::Engage { .. }
                | Order::CombatMove { .. }
                | Order::ReconMove { .. }
                | Order::Scout { .. }
                | Order::Advance { .. }
                | Order::QueueDefense(..)
                | Order::PlaceDefense(..)
                | Order::Train(..)
                | Order::Collect(..)
                | Order::Harvest { .. } | Order::RecoverHarvest{..} => {
                    return Report::Stopped("unexpected queue");
                }
                Order::Deploy { .. } => {
                    // Reconciliation above checks original raw absence,
                    // unique new ready yard and exact witnessed native origin.
                    // A native TryToDeploy may move the maker; a cell change
                    // is not itself a refusal or a successful conversion.
                    if elapsed>=900||!f.auth.permits(j.source.id,Domain::Forces)
                        ||!f.auth.permits(j.source.id,Domain::Production){
                        if elapsed>=900{self.gateway.time_out(CommandScope::Deployment(j.source.id.native));}
                        self.l2.cancel(j.id);
                        self.job=None;
                        // Keep the unresolved ledger even through another
                        // restart. Independent already-paid/ordinary duties
                        // may continue; no second initial deployment.
                        return Report::Waiting;
                    }
                }
                Order::Queue(ty) | Order::Place(ty, _) => {
                    if matches!(j.command,Order::Place(..)){
                        // Exact effect is reconciled above. Do not treat a
                        // same-type building at another site or loss of the old
                        // yard as completion, nor resend a pending placement.
                        if elapsed>=600{
                            self.gateway.time_out(CommandScope::Building);
                            self.l2.cancel(j.id);
                            if !f.autonomous{return Report::Stopped("placement unconfirmed");}
                        }
                        return Report::Waiting;
                    }
                    if !unchanged
                        || !src.is_some_and(|a| a.ready && a.role == Role::Yard)
                        || (!f.autonomous && f.assets.iter().filter(|a| a.role == Role::Yard).count() != 1)
                        || !self
                            .l2
                            .permits(j.id, j.source.id, Domain::Production, &f.auth, f.now)
                    {
                        if f.autonomous {
                            // Preserve the known job and any uncertain debt. Other
                            // categories can continue; a later Ready may re-anchor it.
                            return Report::Waiting;
                        }
                        return Report::Stopped("construction authority lost or expired");
                    }
                    match f.line {
                        Line::Empty if elapsed < 120 || matches!(j.command, Order::Place(..)) => {}
                        Line::Busy(t) if t == ty && matches!(j.command, Order::Queue(_)) => {}
                        Line::Ready(t) if t == ty && f.now>j.sent && f.stamp.tick==f.now => {
                            // Ready is positive evidence that the product is paid.
                            if let Some(job) = self.job.as_mut() {
                                job.paid = true;
                            }
                            if matches!(j.command, Order::Queue(_))
                                && let Some(site) = f.site
                            {
                                self.gateway.effect(
                                    CommandScope::Building,
                                    j.id,
                                    &j.command,
                                    f.now,
                                );
                                let result = self.send(
                                    Job {
                                        command: Order::Place(ty, site),
                                        sent: f.now,
                                        paid: true,
                                        ..j
                                    },
                                    f,
                                    sink,
                                );
                                if f.autonomous && matches!(result, Report::Stopped(_))
                                    && !self.gateway.pending(CommandScope::Building)
                                {
                                    // No accepted placement attempt exists. Keep the
                                    // paid product and original lease; resurvey next frame.
                                    self.job = Some(Job { paid: true, ..j });
                                    return Report::Waiting;
                                }
                                return result;
                            }
                        }
                        _ if f.autonomous => return Report::Waiting,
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
            if f.autonomous {
                // A restored Gateway has no live lease. Match a Ready product
                // to its exact old Queue and create a new authorized lease.
                let old = self.gateway.pending_attempt(CommandScope::Building)
                    .map(|a| (a.task, a.action, a.tick));
                if let Some((old_task, Order::Queue(ty), sent)) = old
                    && f.now > sent && f.line == Line::Ready(ty)
                    && let Some(source) = f.assets.iter().filter(|a| a.ready && a.role == Role::Yard
                        && f.auth.permits(a.id, Domain::Production)
                        && self.l2.holder(&Resource::Actor(a.id)).is_none()).min_by_key(|a| a.id).copied()
                    && let Ok(id) = self.l2.assign(TaskSpec {
                        actor: source.id, domain: Domain::Production, goal: Order::Queue(ty),
                        claims: vec![Resource::Shared("house.building".into())],
                        deadline: f.now.saturating_add(3600), no_progress_limit: 3600,
                    }, &f.auth, f.now)
                {
                    if self.gateway.effect(CommandScope::Building, old_task, &Order::Queue(ty), f.now) {
                        self.job = Some(Job { id, source, cost: 0, paid: true,
                            prior: f.assets.iter().filter(|a| a.ty == ty && a.ready).count(),
                            command: Order::Queue(ty), sent: f.now });
                    } else { self.l2.cancel(id); }
                }
                return Report::Waiting;
            }
            return Report::Complete;
        }
        if f.line != Line::Empty {
            if f.autonomous {
                // A paid product may outlive a Runtime even after its Queue
                // was reconciled. Adopt only in the exclusive Bot seat and
                // only when no unresolved native Building attempt remains.
                if let Line::Ready(ty) = f.line
                    && f.stamp.tick==f.now&&f.own_pages>0
                    && !self.recovered.unresolved(CommandScope::Building)
                    && let Some(source) = f.assets.iter().filter(|a| a.ready && a.role == Role::Yard
                        && f.auth.permits(a.id, Domain::Production)
                        && self.l2.holder(&Resource::Actor(a.id)).is_none()).min_by_key(|a| a.id).copied()
                    && let Ok(id) = self.l2.assign(TaskSpec {
                        actor: source.id, domain: Domain::Production, goal: Order::Queue(ty),
                        claims: vec![Resource::Shared("house.building".into())],
                        deadline: f.now.saturating_add(3600), no_progress_limit: 3600,
                    }, &f.auth, f.now)
                {
                    self.job = Some(Job { id, source, cost: 0, paid: true,
                        prior: f.assets.iter().filter(|a| a.ty == ty && a.ready).count(),
                        command: Order::Queue(ty), sent: f.now });
                }
                return Report::Waiting;
            }
            return Report::Stopped("existing queue reserved for player");
        }
        let mut yards = f.assets.iter().filter(|a| a.role == Role::Yard
            && (!f.autonomous || (a.ready && f.auth.permits(a.id, Domain::Production)
                && self.l2.holder(&Resource::Actor(a.id)).is_none())));
        let (source, domain, command, cost) = if let Some(yard) = yards.next() {
            if !f.autonomous && yards.next().is_some() {
                return Report::Stopped("multiple yards require explicit assignment");
            }
            if !yard.ready || self.spending_quarantined(f) {
                return Report::Waiting;
            }
            let offer = if f.autonomous {
                let Some(offer) = self.plan_offer(f) else { return Report::Waiting; };
                offer
            } else {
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
            let Some(item) = basic else { return Report::Complete; };
            if f.assets.iter().any(|a| a.role == Role::Building(item)) {
                return Report::Waiting;
            }
            let Some(offer) = f
                .offers
                .iter()
                .filter(|o| {
                    o.item == item
                        && o.cost > 0
                        && o.cost <= f.cash.saturating_sub(self.committed())
                })
                .min_by_key(|o| (o.cost, std::cmp::Reverse(o.power), o.product))
            else {
                return Report::Waiting;
            };
                *offer
            };
            let yard=if f.autonomous&&offer.item==Item::Refinery
                &&f.aux_production.regional.as_ref().is_some_and(|q|q.product==offer.product){
                self.regional_yard(f).unwrap_or(yard)
            }else{yard};
            (*yard, Domain::Production, Order::Queue(offer.product), offer.cost)
        } else {
            if f.autonomous && f.assets.iter().any(|a| a.role == Role::Yard && a.ready) {
                return Report::Waiting;
            }
            if self.recovered.initial_pending(){return Report::Waiting;}
            let Some((maker, into)) = f
                .assets
                .iter()
                .filter_map(|a| match a.role {
                    Role::Maker(t)
                        if a.ready
                            && f.auth.permits(a.id, Domain::Forces)
                            && f.auth.permits(a.id, Domain::Production)
                            && f.aux_production.initial_sites.iter().any(|q|q.actor==a.id&&q.admitted(f))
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
                0,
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
            return if f.autonomous { Report::Waiting } else { Report::Stopped("asset outside grant") };
        };
        let result = self.send(
            Job {
                cost,
                paid: false,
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
        );
        if f.autonomous && matches!(command, Order::Queue(_))
            && matches!(result, Report::Stopped(_))
            && !self.gateway.pending(CommandScope::Building)
        {
            self.l2.cancel(id);
            self.job = None;
            return Report::Waiting;
        }
        result
    }
    // Use the existing Legacy ordered-plan selector, not a second priority table.
    // Missing host evidence does not authorize speculative specialist purchases.
    fn plan_offer(&mut self, f: &HostSnapshot) -> Option<Offer> {
        use super::l0::plan_policy::*;
        let n = |item| f.assets.iter().filter(|a| a.role == Role::Building(item)).count();
        let bays = n(Item::Refinery);
        let trucks = f.assets.iter().filter(|a| a.role == Role::Truck).count();
        let free = f.cash.saturating_sub(self.committed()).clamp(0, i32::MAX as i64) as i32;
        let income = None; // No authoritative earned/spent ABI counter.
        let fighters = f.district.as_ref().and_then(|d| d.roster.as_ref()).map_or(0, |r| r.mobile.len());
        let mut admitted = vec![Item::Power, Item::Barracks, Item::Refinery, Item::Weapons,
            Item::Aircraft, Item::Radar, Item::Tech, Item::Repair, Item::Purifier,
            Item::IndustrialPlant, Item::RobotControl, Item::SpySatellite, Item::CloningVats];
        if bays>=2 && trucks>=2 && f.aux_production.shipyard.is_some_and(|q|f.power.is_some_and(|p|p.saturating_add(q.offer.power.min(0))>=0)) && !self.sea_contacts(f.now).is_empty()
            && self.strategy.permits_build(Item::Shipyard) && !self.strategy.recovery_spending() { admitted.push(Item::Shipyard); }
        let owned = BuildPlanOwnedCounts {
            power:n(Item::Power), refinery:bays, barracks:n(Item::Barracks),
            weapons:n(Item::Weapons), aircraft:n(Item::Aircraft), shipyard:n(Item::Shipyard),
            radar:f.assets.iter().filter(|a| a.radar || a.role == Role::Building(Item::Radar)).count(),
            tech:n(Item::Tech), repair:n(Item::Repair), purifier:n(Item::Purifier),
            industrial_plant:n(Item::IndustrialPlant), robot_control:n(Item::RobotControl),
            spy_satellite:n(Item::SpySatellite), cloning_vats:n(Item::CloningVats),
            ..Default::default()
        };
        let ore = self.ore_evidence(f);
        // A lower bound on mineral stock cannot prove that every mineral
        // tile is served. The legacy max-per-bay cap can prove this gate.
        let served = trucks >= super::l0::ore::HARVESTERS_PER_BAY.saturating_mul(bays.max(1));
        // Original investment requires real demand plus funding and either
        // sustained unloading queues or long-haul evidence. Both demand
        // branches still need the current paid-capacity alternative.
        let line_price = f.district.as_ref().and_then(|d| d.roster.as_ref())
            .and_then(|r| r.choices.iter().filter(|c| c.kind == Product::Armor && c.cost > 0)
                .map(|c| c.cost).min());
        let paid_bay = line_price.is_some_and(|p| f.offers.iter().any(|o| o.item == Item::Refinery
            && o.cost > 0 && i64::from(free) >= o.cost.saturating_add(p.saturating_mul(2))));
        let sustained_bay = f.district.as_ref().and_then(|d| d.bay_waiting).is_some_and(|n| n > 0)
            && self.bay_load.sustained(f.now, 1);
        let extra_bay = (ore.is_some_and(|s| s.complete && s.targets(bays).refineries > bays
            && trucks >= bays.saturating_mul(2)
            && (sustained_bay || (s.mean_distance >= 14 && trucks >= bays.saturating_mul(3))))
            || self.regional_yard(f).is_some())
            && bays > 0 && owned.barracks > 0 && owned.weapons > 0
            && f.power.is_some_and(|p| p >= 0) && fighters >= 4
            && self.last_combat.is_some_and(|(at, _, raids)| f.now.saturating_sub(at) <= 180 && raids == 0)
            && !self.strategy.recovering_income() && !self.strategy.recovering_under_fire()
            // Wallet-delta income is not measured native income. Require the
            // original paid-capacity alternative until that counter exists.
            && paid_bay;
        let context = BuildPlanContext {
            admitted_items:&admitted, free, income_rate:income,
            yards:f.assets.iter().filter(|a| a.role == Role::Yard && a.ready).count(),
            refineries:bays, harvesters:trucks, alternate_income:f.aux_production.economy.as_ref().is_some_and(|e|e.at==f.now&&e.alternate_income)&&self.economy_ops.wallet.net_delta(f.now).is_some_and(|d|d>0),
            harvesters_served:trucks>0 && served,
            fighters, can_replace_units:f.assets.iter().any(|a| a.ready && a.role == Role::Building(Item::Weapons))
                && f.assets.iter().any(|a| a.ready && a.role == Role::Building(Item::Barracks)),
            superweapons_enabled:false,
            local_enemies_near_base:0,
            // Only the gated ore-driven refinery branch is projected. Other
            // capacity investments still need native workload and cost facts.
            targets:BuildPlanTargets {refineries:bays.saturating_add(usize::from(extra_bay)).max(1), barracks:owned.barracks.max(1),
                weapons:owned.weapons.max(1), repair:owned.repair.max(1), aircraft:owned.aircraft.max(1)},
            owned,
        };
        let mut offers:Vec<_> = f.offers.iter().copied().filter(|o| o.cost>0
            && (o.item!=Item::Shipyard || f.aux_production.shipyard.is_some_and(|q|q.offer.product==o.product))).collect();
        offers.sort_by_key(|o| (o.cost,std::cmp::Reverse(o.power),o.product));
        let candidates:Vec<_> = offers.iter().map(|o| ResolvedPlanCandidate {item:o.item,type_id:o.product}).collect();
        // An empty bounded survey is not proof of no buildability. Preserve
        // a still-fresh essential appointment but never create one here.
        if offers.is_empty() { return None; }
        let needs_reserve=bays>0 && trucks>=2 && free>=2500
            && BUILD_PLAN_STEPS.iter().take(4).all(|step| n(step.item)>0)
            && f.defense.grid.is_some_and(|g|g.live_drain>0
                && super::l0::finance::projected_power_shortfall(g.output,g.drain));
        let power = if f.power.is_some_and(|p| p<0) || needs_reserve {
            offers.iter().find(|o| o.item==Item::Power).copied()
        } else { None };
        if let Some(step)=BUILD_PLAN_STEPS.iter().take(4).find(|step| n(step.item)==0) {
            if !candidates.iter().any(|c| c.item==step.item) && power.is_none() { return None; }
        }
        // Optional gates are evaluated anew; no forecast-based bypass.
        let choice = choose_build_plan_step(context,&candidates,None);
        let selected = power.or_else(|| choice.and_then(|c| offers.iter().find(|o| o.product==c.type_id).copied()));
        let Some(offer) = selected else { self.clear_saving(); return None; };
        let available = i64::from(free).saturating_sub(if self.essential_offer(f,offer.item)
            ||self.strategy.recovery_spending(){0}else{self.cash_cushion(f)});
        let miner = self.last_miner_reserve(f);
        if offer.cost > available {
            // Protect the first buildable opening dependency or an actual
            // power deficit without pretending we have measured cash flow.
            if self.essential_offer(f, offer.item) {
                self.saving = Some(SavingAppointment {
                    item: offer.item, product: offer.product, cost: offer.cost, verified: f.now,
                });
                self.yard_hold = offer.cost;
            } else {
                self.clear_saving();
            }
            return None;
        }
        self.clear_saving();
        // Last-miner recovery takes precedence if both purchases cannot fit.
        if miner > 0 && available < offer.cost.saturating_add(miner) {
            return None;
        }
        Some(offer)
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
            _ => {
                if matches!(j.command, Order::Queue(_)) && !self.gateway.pending(CommandScope::Building) {
                    self.job = None;
                }
                Report::Stopped("command rejected; inspect before rearming")
            },
        }
    }
}
