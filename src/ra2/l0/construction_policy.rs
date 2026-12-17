//! Construction-request lifecycle migrated from Legacy
//! `sim/strategy/assist/build.rs::build_next`. Candidate discovery and native
//! commands remain in the host; this module owns the bounded saving, queue,
//! funding, harvester-reserve, and site-preflight decisions.

use super::build_policy::{BuildAdmission, BuildQueue, BuildQueues};
use super::finance::{can_save_for, investment_hold};
use super::plan_policy::BuildPlanItem;

pub const BUILD_HOLD_FRAMES: u64 = 600;
pub const RESEARCH_BANK_FRAMES: u64 = 900;
pub const INVESTMENT_RETRY_FRAMES: u64 = 450;
pub const SITE_PREFLIGHT_RETRY_FRAMES: u64 = 150;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InvestmentBankState {
    pub target: Option<(i64, u64)>,
    pub retry_after: u64,
}

impl InvestmentBankState {
    pub fn active(self, now: u64) -> Option<i64> {
        self.target.filter(|(_, until)| now < *until).map(|(id, _)| id)
    }

    pub fn interrupt(mut self, now: u64) -> Self {
        if self.target.take().is_some() {
            self.retry_after = self.retry_after.max(now.saturating_add(INVESTMENT_RETRY_FRAMES));
        }
        self
    }

    /// Hold a selected optional investment for at most one minute of measured
    /// income. The appointment cannot be renewed by selecting the same target
    /// every frame.
    pub fn hold(mut self, now: u64, type_id: i64, free: i32, price: i32,
        income: Option<i32>) -> (Self, i32) {
        if free >= price {
            self.target = None;
            return (self, 0);
        }
        if let Some((selected, until)) = self.target {
            if selected != type_id || now >= until {
                return (self.interrupt(now), 0);
            }
        }
        if !income.is_some_and(|rate| rate > 0
            && i64::from(price) - i64::from(free) <= i64::from(rate))
        {
            return (self.interrupt(now), 0);
        }
        if now < self.retry_after { return (self, 0); }
        if self.target.is_none() {
            self.target = Some((type_id, now.saturating_add(RESEARCH_BANK_FRAMES)));
        }
        (self, price.max(0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SitePreflight {
    /// Walls and products whose site is proven by another native workflow.
    NotRequired,
    Legal,
    /// No legal site was found. The optional page continues a bounded native
    /// placement scan on the next attempt.
    Blocked { next_page: Option<usize> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteScanUpdate {
    Unchanged,
    Clear,
    ContinueAt(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteRetryUpdate {
    Unchanged,
    Clear,
    RetryAt(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstructionDeclineReason {
    CandidateUnavailable,
    QualityBankProtected,
    StrategicWeaponsDisabled,
    StrategicFundsUnavailable,
    BothQueuesBusy,
    RequestedQueueBusy,
    NativeBuildRefused,
    ProducerUnavailable,
    BlackoutConsumer,
    AlreadyInProduction,
    RequestCooldown,
    SiteRetryActive,
    InsufficientFunds,
    HarvesterReserveProtected,
    NoLegalSite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstructionAction {
    Declined(ConstructionDeclineReason),
    Saving,
    Queue { type_id: i64, queue: BuildQueue },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstructionStateUpdate {
    pub plan_hold: Option<(usize, u64)>,
    pub yard_reserve: i32,
    pub research_bank: InvestmentBankState,
    pub research_bank_interrupted: bool,
    pub note_research_wait: Option<i64>,
    pub clear_research_wait: Option<i64>,
    pub site_retry: SiteRetryUpdate,
    pub site_scan: SiteScanUpdate,
}

impl ConstructionStateUpdate {
    fn initial(bank: InvestmentBankState) -> Self {
        Self {
            plan_hold: None,
            yard_reserve: 0,
            research_bank: bank,
            research_bank_interrupted: false,
            note_research_wait: None,
            clear_research_wait: None,
            site_retry: SiteRetryUpdate::Unchanged,
            site_scan: SiteScanUpdate::Unchanged,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstructionDecision {
    pub action: ConstructionAction,
    pub state: ConstructionStateUpdate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstructionRequestFacts {
    pub now: u64,
    pub type_id: i64,
    pub item: BuildPlanItem,
    pub plan_step: Option<usize>,
    pub previous_plan_hold: Option<(usize, u64)>,
    pub queue: BuildQueue,
    pub queues: BuildQueues,

    /// Result of the complete research/native candidate gate evaluated before
    /// power substitution and request execution.
    pub candidate_available: bool,
    pub native_can_build: bool,
    pub producer_available: bool,
    pub draws_power: bool,
    pub power_blackout: bool,
    pub already_in_production: bool,
    pub request_on_cooldown: bool,

    pub superweapons_enabled: bool,
    pub strategic_funds_available: bool,
    pub emergency_spending: bool,
    pub under_attack: bool,
    pub power_short: bool,
    pub foreign_technology: bool,
    pub research_power_prerequisite: bool,
    pub is_research_type: bool,

    pub price: i32,
    pub free: i32,
    pub income_rate: Option<i32>,
    pub quality_reserve: i32,
    pub harvester_reserve: i32,
    pub earns_its_keep: bool,
    pub recovery_price_unfundable: bool,

    pub refineries: usize,
    pub harvesters: usize,
    pub weapons_factories: usize,
    pub barracks: usize,
    pub focused_outpost: bool,
    pub mobilizing: bool,
    pub recovering_income: bool,

    pub is_wall: bool,
    pub site_retry_after: Option<u64>,
    pub site: SitePreflight,
    pub research_bank: InvestmentBankState,
}

fn research_item(item: BuildPlanItem) -> bool {
    matches!(item, BuildPlanItem::Aircraft | BuildPlanItem::Radar | BuildPlanItem::Tech
        | BuildPlanItem::Superweapon | BuildPlanItem::SupportSuperweapon)
}

fn strategic_item(item: BuildPlanItem) -> bool {
    matches!(item, BuildPlanItem::Superweapon | BuildPlanItem::SupportSuperweapon)
}

fn essential_request(f: ConstructionRequestFacts) -> bool {
    matches!(f.item, BuildPlanItem::Power | BuildPlanItem::Radar
        | BuildPlanItem::Aircraft | BuildPlanItem::Tech | BuildPlanItem::Repair)
        || f.item == BuildPlanItem::Refinery && f.refineries == 0
        || f.item == BuildPlanItem::Weapons && f.weapons_factories == 0
        || f.item == BuildPlanItem::Barracks && f.barracks == 0
        || f.under_attack
}

fn plan_hold(f: ConstructionRequestFacts) -> Option<(usize, u64)> {
    let step = f.plan_step?;
    let until = match f.previous_plan_hold {
        Some((held_step, until)) if held_step == step && f.now < until => until,
        _ => f.now.saturating_add(BUILD_HOLD_FRAMES),
    };
    Some((step, until))
}

fn researching(f: ConstructionRequestFacts) -> bool {
    let foreign_research = f.foreign_technology && f.refineries > 0 && f.harvesters > 0
        && !f.under_attack && !f.emergency_spending;
    !f.power_short && !f.under_attack
        && (foreign_research || f.research_power_prerequisite || research_item(f.item))
}

fn reserve_for_request(
    f: ConstructionRequestFacts,
    bank: InvestmentBankState,
) -> (InvestmentBankState, i32) {
    if f.item == BuildPlanItem::Refinery && f.refineries == 0
        && !f.recovery_price_unfundable
        && (f.free >= f.price || f.income_rate.is_none_or(|rate| rate > 0))
    {
        return (bank, f.free.max(0));
    }
    if f.item == BuildPlanItem::Refinery && f.focused_outpost
        && can_save_for(f.free, f.price, f.income_rate)
    {
        return (bank, investment_hold(f.free, f.price));
    }
    if f.item == BuildPlanItem::Power && f.power_short && !f.recovery_price_unfundable {
        return (bank, f.free.max(0));
    }
    if f.item == BuildPlanItem::Weapons && !f.recovery_price_unfundable
        && f.mobilizing && f.weapons_factories == 0
    {
        return (bank, f.free.max(0));
    }
    if matches!(f.item, BuildPlanItem::Power | BuildPlanItem::Weapons)
        && !f.recovery_price_unfundable && f.recovering_income
    {
        return (bank, f.free.max(0));
    }

    let foreign_research = f.foreign_technology && f.refineries > 0 && f.harvesters > 0
        && !f.under_attack && !f.emergency_spending;
    let uses_research_bank = foreign_research
        || f.item == BuildPlanItem::Power && f.research_power_prerequisite
        || matches!(f.item, BuildPlanItem::Aircraft | BuildPlanItem::Radar | BuildPlanItem::Tech)
            && !f.under_attack
        || strategic_item(f.item) && f.quality_reserve == 0;
    if uses_research_bank {
        return bank.hold(f.now, f.type_id, f.free, f.price, f.income_rate);
    }
    (bank, 0)
}

fn decline(reason: ConstructionDeclineReason, state: ConstructionStateUpdate)
    -> ConstructionDecision {
    ConstructionDecision { action: ConstructionAction::Declined(reason), state }
}

/// Evaluate one already-selected construction request and return the state
/// changes the host must apply. No credits are forecast as spendable and no
/// queue command is emitted here.
pub fn decide_construction_request(f: ConstructionRequestFacts) -> ConstructionDecision {
    let mut state = ConstructionStateUpdate::initial(f.research_bank);

    // Legacy stops before recomputing the plan when both native construction
    // strips are occupied. Preserve only an unexpired existing appointment.
    if f.queues.building.busy() && f.queues.defense.busy() {
        state.plan_hold = f.previous_plan_hold.filter(|(_, until)| f.now < *until);
        return decline(ConstructionDeclineReason::BothQueuesBusy, state);
    }

    if !f.candidate_available {
        return decline(ConstructionDeclineReason::CandidateUnavailable, state);
    }
    if f.quality_reserve > 0 && !f.emergency_spending
        && matches!(f.item, BuildPlanItem::Radar | BuildPlanItem::Aircraft | BuildPlanItem::Tech)
    {
        return decline(ConstructionDeclineReason::QualityBankProtected, state);
    }
    if strategic_item(f.item) {
        if !f.superweapons_enabled {
            return decline(ConstructionDeclineReason::StrategicWeaponsDisabled, state);
        }
        if !f.strategic_funds_available {
            return decline(ConstructionDeclineReason::StrategicFundsUnavailable, state);
        }
    }

    state.plan_hold = plan_hold(f);
    if !f.native_can_build {
        return decline(ConstructionDeclineReason::NativeBuildRefused, state);
    }
    if !f.producer_available {
        return decline(ConstructionDeclineReason::ProducerUnavailable, state);
    }
    if f.draws_power && f.power_blackout {
        return decline(ConstructionDeclineReason::BlackoutConsumer, state);
    }
    match f.queues.admission(f.queue) {
        BuildAdmission::BothBusy => {
            return decline(ConstructionDeclineReason::BothQueuesBusy, state);
        }
        BuildAdmission::RequestedQueueBusy => {
            return decline(ConstructionDeclineReason::RequestedQueueBusy, state);
        }
        BuildAdmission::Building | BuildAdmission::Defense => {}
    }
    if f.already_in_production {
        return decline(ConstructionDeclineReason::AlreadyInProduction, state);
    }
    if f.request_on_cooldown {
        return decline(ConstructionDeclineReason::RequestCooldown, state);
    }
    if !f.is_wall && f.site_retry_after.is_some_and(|at| f.now < at) {
        return decline(ConstructionDeclineReason::SiteRetryActive, state);
    }

    let is_researching = researching(f);
    if !is_researching {
        let interrupted = state.research_bank.target.is_some();
        state.research_bank = state.research_bank.interrupt(f.now);
        state.research_bank_interrupted = interrupted;
    }
    let (bank, reserve) = reserve_for_request(f, state.research_bank);
    state.research_bank = bank;
    state.yard_reserve = reserve;
    if is_researching && reserve > 0 && f.is_research_type {
        state.note_research_wait = Some(f.type_id);
    }

    if f.free < f.price
        || !essential_request(f) && f.free.saturating_sub(f.quality_reserve) < f.price
    {
        return ConstructionDecision { action: if reserve > 0 {
            ConstructionAction::Saving
        } else {
            ConstructionAction::Declined(ConstructionDeclineReason::InsufficientFunds)
        }, state };
    }

    // The native request will consume the price immediately from this frame's
    // shared budget, so no unspent yard reserve survives a funded submission.
    state.yard_reserve = 0;
    if !f.earns_its_keep
        && f.free.saturating_sub(f.price) < f.harvester_reserve
    {
        return decline(ConstructionDeclineReason::HarvesterReserveProtected, state);
    }

    match f.site {
        SitePreflight::Blocked { next_page } if !f.is_wall => {
            let interrupted = state.research_bank.target.is_some();
            state.research_bank = state.research_bank.interrupt(f.now);
            state.research_bank_interrupted |= interrupted;
            state.plan_hold = None;
            state.yard_reserve = 0;
            state.note_research_wait = None;
            state.site_retry = SiteRetryUpdate::RetryAt(
                f.now.saturating_add(SITE_PREFLIGHT_RETRY_FRAMES),
            );
            state.site_scan = next_page.map_or(SiteScanUpdate::Clear, SiteScanUpdate::ContinueAt);
            return decline(ConstructionDeclineReason::NoLegalSite, state);
        }
        SitePreflight::Legal if !f.is_wall => {
            state.site_retry = SiteRetryUpdate::Clear;
            state.site_scan = SiteScanUpdate::Clear;
        }
        SitePreflight::NotRequired | SitePreflight::Legal
        | SitePreflight::Blocked { .. } => {}
    }

    state.clear_research_wait = Some(f.type_id);
    ConstructionDecision {
        action: ConstructionAction::Queue { type_id: f.type_id, queue: f.queue },
        state,
    }
}
