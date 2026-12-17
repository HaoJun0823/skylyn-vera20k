//! L1 production decision, L0 observed factory facts and L2 persistent order.
//! The native writer still needs a verified factory/receipt adapter. A Boolean
//! submission return never establishes production, failure, or causal credit.
use crate::core::*;
use super::{guard, l0::finance::{Budget,FinanceFrame}, world::{Action, Goal, World}};
use std::collections::{BTreeMap, BTreeSet};

pub type ProductType = i64;
pub type LineId = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DecisionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ticket {
    pub decision: DecisionId,
    pub attempt: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactoryChoice {
    Fixed(ActorId),
    /// L1 explicitly delegates selection among these factory identities.
    Delegated(BTreeSet<ActorId>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductionDecision {
    pub id: DecisionId,
    pub product: ProductType,
    pub quantity: u32,
    pub priority: i32,
    pub max_unit_cost: Option<i32>,
    pub reserve_credits: i32,
    pub factory: FactoryChoice,
    pub allow_resume: bool,
    pub deadline: Tick,
    pub no_progress_limit: Tick,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoryFacts {
    /// Shared native line identity, not necessarily the building identity.
    pub line: LineId,
    pub buildable: BTreeSet<ProductType>,
    pub idle: Fact<bool>,
    pub ready: Fact<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReceiptEffect {
    Delivered(ActorId),
    ReadyStructure(ActorId),
    /// The host positively proves this attempt has no remaining effect.
    NoEffect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductionReceipt {
    pub ticket: Ticket,
    pub factory: ActorId,
    pub product: ProductType,
    pub tick: Tick,
    pub effect: ReceiptEffect,
}

#[derive(Clone, Debug, Default)]
pub struct ProductionFacts {
    pub factories: BTreeMap<ActorId, FactoryFacts>,
    /// Adapter-verified correlations only. Neither a new nearby object nor a
    /// queue disappearing is sufficient evidence to construct this receipt.
    pub receipts: BTreeMap<Ticket, ProductionReceipt>,
    /// Current positive native handoff evidence; not inferred from a timer.
    pub handoff_ready: BTreeSet<ActorId>,
    pub finance: Option<FinanceFrame>,
    pub placement: Option<super::placement_job::PlacementFrame>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseReason {
    NoEligibleFactory,
    FactoryUnavailable,
    AuthorityChanged,
    Deadline,
    Unconfirmed,
    NoEffect,
    ReservationConflict,
    ClockReset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductionState {
    Queued,
    Running,
    Paused(PauseReason),
    Completed,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub ticket: Ticket,
    pub factory: ActorId,
    pub line: LineId,
    pub submitted_at: Tick,
    pub immediate_accepted: bool,
    pub reserved_cost: i32,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ProductionWait { FinanceUnknown, CostUnknown, PriceExceeded, InsufficientFunds, NativeLineBusy, ResourcesBusy, BudgetExhausted }

#[derive(Clone, Debug)]
pub struct ProductionOrder {
    pub decision: ProductionDecision,
    pub state: ProductionState,
    /// Cumulative distinct deliveries, not current live unit count.
    pub delivered: BTreeSet<ActorId>,
    pub pending: Option<Pending>,
    pub site: Option<super::placement_job::SiteJob>,
    pub assignment: Option<TaskId>,
    pub waiting: Option<ProductionWait>,
    pub factory: Option<ActorId>,
    pub line: Option<LineId>,
    epoch: u64,
    next_attempt: u64,
}
impl ProductionOrder {
    pub fn remaining(&self) -> u32 {
        self.decision.quantity.saturating_sub(self.delivered.len() as u32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderError {
    InvalidDecision,
    IdentityConflict,
    UnknownDecision,
    CannotResume,
}

#[derive(Default)]
pub struct ProductionBook {
    orders: BTreeMap<DecisionId, ProductionOrder>,
    credited: BTreeSet<ActorId>,
}

/// Read-only L0 query: known eligible and currently ready factories (line idle is checked at dispatch).
/// No substitute is considered outside the L1-declared set.
pub fn eligible(decision: &ProductionDecision, world: &World) -> Vec<ActorId> {
    world.production.factories.iter().filter_map(|(&id, f)| {
        let selected = match &decision.factory {
            FactoryChoice::Fixed(a) => *a == id,
            FactoryChoice::Delegated(ids) => ids.contains(&id),
        };
        (selected && world.authority.permits(id, Domain::Production)
            && f.ready.known() == Some(&true)
            && f.buildable.contains(&decision.product)).then_some(id)
    }).collect()
}

impl ProductionBook {
    pub(crate) fn pending_on(&self, actor:ActorId)->bool { self.orders.values().any(|o|o.pending.as_ref().is_some_and(|p|p.factory==actor)) }
    pub(crate) fn is_delivered(&self, actor: ActorId) -> bool { self.credited.contains(&actor) }
    pub fn available_budget(&self,world:&World)->Option<Budget> {
        let finance=world.production.finance.as_ref()?;
        let reserved=self.orders.values().filter_map(|o|o.pending.as_ref())
            .filter(|p|!finance.accounted.contains(&p.ticket))
            .fold(0i32,|sum,p|sum.saturating_add(p.reserved_cost));
        finance.budget(world.tick,reserved)
    }
    pub(crate) fn has_open_order(&self)->bool {
        self.orders.values().any(|o|o.pending.is_some() ||
            matches!(o.state,ProductionState::Queued|ProductionState::Running|ProductionState::Paused(_)))
    }
    pub fn get(&self, id: DecisionId) -> Option<&ProductionOrder> {
        self.orders.get(&id)
    }
    pub fn accept(&mut self, decision: ProductionDecision, world: &World)
        -> Result<DecisionId, OrderError>
    {
        if let Some(old) = self.orders.get(&decision.id) {
            return if old.decision == decision { Ok(decision.id) }
                else { Err(OrderError::IdentityConflict) };
        }
        if decision.id.0 == 0 || decision.quantity == 0
            || decision.deadline <= world.tick || decision.no_progress_limit == 0
            || decision.reserve_credits<0 || decision.max_unit_cost.is_some_and(|cost|cost<0)
            || matches!(&decision.factory, FactoryChoice::Delegated(ids) if ids.is_empty())
        { return Err(OrderError::InvalidDecision); }
        let id = decision.id;
        self.orders.insert(id, ProductionOrder {
            decision, state: ProductionState::Queued, delivered: BTreeSet::new(),
            pending: None, site: None, assignment: None, waiting:None, factory: None, line: None,
            epoch: world.authority.epoch, next_attempt: 1,
        });
        Ok(id)
    }
    /// Explicit L1 resume. Never resubmit an ambiguous in-flight operation.
    /// The original fixed choice, quantity and deadline remain unchanged.
    pub fn resume(&mut self, id: DecisionId, world: &World) -> Result<(), OrderError> {
        let o = self.orders.get_mut(&id).ok_or(OrderError::UnknownDecision)?;
        if !matches!(o.state, ProductionState::Paused(_)) || !o.decision.allow_resume
            || o.remaining() == 0 || world.tick >= o.decision.deadline
        { return Err(OrderError::CannotResume); }
        if let Some(job)=o.site.as_ref(){
            let Some(p)=o.pending.as_ref() else{return Err(OrderError::CannotResume);};
            if matches!(job.phase,super::placement_job::SitePhase::Awaiting(_)|super::placement_job::SitePhase::Placed(_))
                || !world.authority.permits(p.factory,Domain::Production)
                || !world.production.factories.get(&p.factory).is_some_and(|f|f.line==p.line)
                || !world.production.placement.as_ref().is_some_and(|f|f.observed_at==world.tick
                    && f.ready.get(&p.ticket)==Some(&job.paid))
            {return Err(OrderError::CannotResume);}
        }else if o.pending.is_some() || eligible(&o.decision,world).is_empty(){
            return Err(OrderError::CannotResume);
        }
        // A paid site remains bound to its original factory even on a duplicate
        // render. The next distinct tick still has to reacquire the L2 lease.
        if let Some(p)=o.pending.as_ref(){o.factory=Some(p.factory);o.line=Some(p.line);}
        o.epoch = world.authority.epoch;
        o.waiting=None;
        o.state = ProductionState::Queued;
        Ok(())
    }
    pub fn cancel(&mut self, id: DecisionId, l2: &mut Coordinator<Goal>) {
        if let Some(o) = self.orders.get_mut(&id) {
            if o.state == ProductionState::Completed { return; }
            if let Some(task) = o.assignment.take() { l2.cancel(task); }
            o.waiting=None;
            o.state = ProductionState::Cancelled;
        }
    }
    pub fn cancel_all(&mut self, l2: &mut Coordinator<Goal>) {
        for id in self.orders.keys().copied().collect::<Vec<_>>() {
            self.cancel(id, l2);
        }
    }
    fn pause(o: &mut ProductionOrder, why: PauseReason, l2: &mut Coordinator<Goal>) {
        if let Some(task) = o.assignment.take() { l2.cancel(task); }
        o.factory = None;
        o.line = None;
        o.waiting = None;
        o.state = ProductionState::Paused(why);
    }
    /// Reconcile positive, correlated effects even for paused/cancelled orders.
    /// Historical effects do not regrant permission or revive an order.
    pub(crate) fn reconcile(&mut self, world: &World, l2: &mut Coordinator<Goal>) {
        for o in self.orders.values_mut() {
            if let Some(p) = o.pending.clone() {
                if let Some(r) = world.production.receipts.get(&p.ticket) {
                    if r.ticket == p.ticket && r.factory == p.factory
                        && r.product == o.decision.product
                        && r.tick >= p.submitted_at && r.tick <= world.tick
                    {
                        match r.effect.clone() {
                            ReceiptEffect::ReadyStructure(entity) if entity.session==p.factory.session
                                && entity!=p.factory && o.site.is_none() => {
                                o.site=Some(super::placement_job::SiteJob::new(super::placement_job::PaidProduct{
                                    ticket:p.ticket,factory:p.factory,entity,product:o.decision.product}));
                            }
                            ReceiptEffect::Delivered(id) if o.site.is_none() && id != p.factory && id.session == p.factory.session
                                && self.credited.insert(id) => {
                                o.delivered.insert(id);
                                o.pending = None;
                                if o.remaining() == 0 && o.state != ProductionState::Cancelled {
                                    if let Some(t) = o.assignment.take() {
                                        l2.observe(t, Evidence::Satisfied, world.tick);
                                    }
                                    o.state = ProductionState::Completed;
                                } else if let Some(t) = o.assignment {
                                    l2.observe(t, Evidence::Remaining(u64::from(o.remaining())), world.tick);
                                }
                            }
                            ReceiptEffect::NoEffect if o.site.is_none() => {
                                o.pending = None;
                                if !matches!(o.state, ProductionState::Cancelled | ProductionState::Completed) {
                                    Self::pause(o, PauseReason::NoEffect, l2);
                                }
                            }
                            _ => {} // duplicate identity or invalid receipt stays ambiguous
                        }
                    }
                }
            }
            if let Some(job)=o.site.as_mut(){
                if let Some(frame)=world.production.placement.as_ref().filter(|f|f.observed_at==world.tick){
                    if let Some(receipt)=frame.receipts.get(&job.paid.ticket){
                        job.reconcile(*receipt,world.tick);
                    }
                }
                if let super::placement_job::SitePhase::Placed(id)=job.phase{
                    if self.credited.insert(id){
                        o.delivered.insert(id);o.pending=None;o.site=None;
                        if o.remaining()==0 && o.state!=ProductionState::Cancelled{
                            if let Some(t)=o.assignment.take(){l2.observe(t,Evidence::Satisfied,world.tick);}
                            o.state=ProductionState::Completed;
                        }
                    }
                }
            }
            // Removal is terminal evidence, not a refund or delivery. A
            // contradictory placement receipt must be resolved by the host.
            let removed=o.site.as_ref().zip(o.pending.as_ref()).is_some_and(|(job,p)|
                world.production.placement.as_ref().filter(|f|f.observed_at==world.tick)
                    .is_some_and(|f|!f.receipts.contains_key(&p.ticket)
                        && !f.ready.contains_key(&p.ticket)
                        && f.removals.get(&p.ticket).is_some_and(|r|
                            job.confirms_removal(*r,p.submitted_at,world.tick))));
            if removed{
                o.pending=None;o.site=None;
                if !matches!(o.state,ProductionState::Cancelled|ProductionState::Completed){
                    Self::pause(o,PauseReason::NoEffect,l2);
                }
            }
            if !matches!(o.state, ProductionState::Queued | ProductionState::Running) { continue; }
            if o.epoch != world.authority.epoch {
                Self::pause(o, PauseReason::AuthorityChanged, l2);
            } else if world.tick >= o.decision.deadline {
                Self::pause(o, PauseReason::Deadline, l2);
            } else if let Some(t) = o.assignment {
                let valid = o.factory.zip(o.line).is_some_and(|(id, line)| {
                    world.authority.permits(id, Domain::Production)
                        && world.production.factories.get(&id).is_some_and(|f|
                            f.line == line && (o.site.is_some() || (f.ready.known() == Some(&true)
                                && f.buildable.contains(&o.decision.product))))
                });
                if !valid {
                    Self::pause(o, PauseReason::FactoryUnavailable, l2);
                } else if l2.task(t).is_none_or(|t| !t.state.active()) {
                    Self::pause(o, PauseReason::Unconfirmed, l2);
                } else {
                    l2.observe(t, Evidence::Remaining(u64::from(o.remaining())), world.tick);
                    if l2.task(t).is_none_or(|t| !t.state.active()) {
                        Self::pause(o, PauseReason::Unconfirmed, l2);
                    }
                }
            }
        }
    }
    /// Assign a physical factory and its native shared line in the SAME L2
    /// resource ledger as movement tasks. One new attempt per budget unit.
    pub(crate) fn drive(&mut self, world: &World, l2: &mut Coordinator<Goal>,
        gateway: &mut Gateway<Action>, sink: &mut impl CommandSink<Action>,
        remaining: &mut usize, excluded: &BTreeSet<ActorId>)
    {
        let mut budget=self.available_budget(world);
        let mut uncertain_lines: BTreeSet<_> = self.orders.values()
            .filter_map(|o| o.pending.as_ref().map(|p| p.line)).collect();
        let mut uncertain_factories: BTreeSet<_> = self.orders.values()
            .filter_map(|o| o.pending.as_ref().map(|p| p.factory)).collect();
        let mut order_ids: Vec<_> = self.orders.keys().copied().collect();
        order_ids.sort_by_key(|id| (std::cmp::Reverse(self.orders[id].decision.priority), *id));
        for id in order_ids {
            let o = self.orders.get_mut(&id).expect("order id");
            if !matches!(o.state, ProductionState::Queued | ProductionState::Running){continue;}
            if let Some(job)=o.site.as_mut(){
                if *remaining==0{continue;}
                if o.assignment.is_none(){
                    let Some(p)=o.pending.as_ref() else{continue;};
                    if excluded.contains(&p.factory)||!world.authority.permits(p.factory,Domain::Production)
                        || !world.production.factories.get(&p.factory).is_some_and(|f|f.line==p.line)
                        || !world.production.placement.as_ref().is_some_and(|f|f.observed_at==world.tick
                            && f.ready.get(&p.ticket)==Some(&job.paid)){continue;}
                    let spec=TaskSpec{actor:p.factory,domain:Domain::Production,
                        goal:Goal::Produce{decision:o.decision.id},
                        claims:vec![Resource::Shared(format!("ra2:production-line:{}",p.line))],
                        deadline:o.decision.deadline,no_progress_limit:o.decision.no_progress_limit};
                    let replace=guard::replacement(l2,p.factory);
                    let Ok(ids)=l2.assign_replacing(vec![spec],&replace,&world.authority,world.tick) else{continue;};
                    o.assignment=Some(ids[0]);o.factory=Some(p.factory);o.line=Some(p.line);
                    o.state=ProductionState::Running;
                }
                let (Some(task),Some(factory))=(o.assignment,o.factory) else{continue;};
                if excluded.contains(&factory){continue;}
                let Some(frame)=world.production.placement.as_ref().filter(|f|f.observed_at==world.tick) else{continue;};
                if frame.ready.get(&job.paid.ticket)!=Some(&job.paid){continue;}
                let Some(sites)=frame.sites.get(&job.paid.ticket) else{continue;};
                let Some(cell)=job.candidate(world.tick,sites) else{continue;};
                let mut proposed=job.clone();
                let Some(attempt)=proposed.submitted(cell,world.tick) else{continue;};
                let Some(t)=l2.task(task) else{continue;};
                let result=gateway.submit(l2,&world.authority,world.tick,Proposal{
                    task,revision:t.revision,actor:factory,domain:Domain::Production,
                    action:Action::Place{attempt}},sink);
                if matches!(result,Submit::Submitted|Submit::Rejected){
                    *job=proposed;*remaining-=1;
                }
                continue;
            }
            if o.pending.is_some(){continue;}
            o.waiting=None;
            let Some(funds)=budget.as_mut() else {o.waiting=Some(ProductionWait::FinanceUnknown);continue;};
            let Some(cost)=world.production.finance.as_ref().and_then(|f|f.cost(o.decision.product))
                else {o.waiting=Some(ProductionWait::CostUnknown);continue;};
            if o.decision.max_unit_cost.is_some_and(|limit|cost>limit) {
                o.waiting=Some(ProductionWait::PriceExceeded);continue;
            }
            if funds.reserving(o.decision.reserve_credits).free<cost {
                o.waiting=Some(ProductionWait::InsufficientFunds);continue;
            }
            if o.assignment.is_none() {
                let candidates = eligible(&o.decision, world);
                if candidates.is_empty() {
                    Self::pause(o, PauseReason::NoEligibleFactory, l2);
                    continue;
                }
                for factory in candidates {
                    let line = world.production.factories[&factory].line;
                    if excluded.contains(&factory)||uncertain_lines.contains(&line) || uncertain_factories.contains(&factory) { continue; }
                    let spec = TaskSpec {
                        actor: factory, domain: Domain::Production,
                        goal: Goal::Produce { decision: o.decision.id },
                        claims: vec![Resource::Shared(format!("ra2:production-line:{line}"))],
                        deadline: o.decision.deadline,
                        no_progress_limit: o.decision.no_progress_limit,
                    };
                    let replace=guard::replacement(l2,factory);
                    if let Ok(ids) = l2.assign_replacing(vec![spec], &replace, &world.authority, world.tick) {
                        let id=ids[0];
                        o.assignment = Some(id); o.factory = Some(factory); o.line = Some(line);
                        o.state = ProductionState::Running;
                        l2.observe(id, Evidence::Remaining(u64::from(o.remaining())), world.tick);
                        break;
                    }
                }
                // A busy reservation is a wait, not a new strategic decision.
                if o.assignment.is_none() { o.waiting=Some(ProductionWait::ResourcesBusy);continue; }
            }
            if *remaining == 0 { o.waiting=Some(ProductionWait::BudgetExhausted);continue; }
            let (Some(task), Some(factory), Some(line)) = (o.assignment, o.factory, o.line)
                else { continue; };
            if excluded.contains(&factory)||uncertain_lines.contains(&line) || uncertain_factories.contains(&factory) { o.waiting=Some(ProductionWait::ResourcesBusy);continue; }
            if !world.production.factories.get(&factory).is_some_and(|f|
                f.line == line && f.ready.known() == Some(&true)
                    && f.idle.known() == Some(&true) && f.buildable.contains(&o.decision.product))
            { o.waiting=Some(ProductionWait::NativeLineBusy);continue; }
            let Some(next) = o.next_attempt.checked_add(1) else {
                Self::pause(o, PauseReason::Unconfirmed, l2); continue;
            };
            let ticket = Ticket { decision: o.decision.id, attempt: o.next_attempt };
            let action = Action::Produce { ticket, product: o.decision.product, line };
            let result = gateway.submit(l2, &world.authority, world.tick,
                Proposal { task, revision: l2.task(task).expect("active production task").revision, actor: factory, domain: Domain::Production, action }, sink);
            match result {
                Submit::Submitted | Submit::Rejected => {
                    *remaining -= 1;
                    // Even a Boolean rejection is not a correlated no-effect
                    // receipt. Hold the quote until the host settles it.
                    *funds=funds.after_commitment(cost);
                    o.next_attempt = next;
                    uncertain_lines.insert(line);
                    uncertain_factories.insert(factory);
                    o.pending = Some(Pending { ticket, factory, line,
                        submitted_at: world.tick, immediate_accepted: result == Submit::Submitted, reserved_cost:cost });
                }
                Submit::Denied => Self::pause(o, PauseReason::AuthorityChanged, l2),
                Submit::Deferred | Submit::Duplicate => {}
            }
        }
    }
}
