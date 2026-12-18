//! Persistent strategic objective migrated from Legacy `assist/strategy.rs`.
//! The host projects census, economy, visible threats, and remembered ore;
//! this module only holds deterministic cross-frame policy state.

use std::collections::{BTreeMap, VecDeque};

use super::plan_policy::BuildPlanItem;

pub type Cell = (u16, u16);

pub const FAR_FIELD_STOCK: u32 = 16;
pub const FAR_FROM_YARD_CELLS: i32 = 24;
pub const FAR_FROM_REFINERY_CELLS: i32 = 16;
pub const BASE_RAID_CELLS: i32 = 18;
pub const MIN_DIRECTIVE_FRAMES: u64 = 300;
pub const ECONOMY_STABLE_FRAMES: u64 = 120;
pub const BASE_QUIET_FRAMES: u64 = 150;
pub const FORCE_SAMPLE_FRAMES: u64 = 120;
pub const FORCE_HISTORY_FRAMES: u64 = 3_600;
pub const MIN_RECOVERY_FRAMES: u64 = 450;
pub const MAX_RECOVERY_FRAMES: u64 = 2_700;
pub const ARMY_TO_ATTACK: usize = 10;

pub const fn recovery_target(peak: i32) -> i32 {
    let scaled = (if peak > 0 { peak } else { 0 }) / 4 * 3;
    if scaled > 1_200 { scaled } else { 1_200 }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Objective {
    RecoverYard,
    RecoverIncome,
    HoldBase,
    RebuildArmy,
    #[default]
    Muster,
    ExpandOre,
    PressAttack,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signals {
    pub campaign: bool,
    pub field_without_builder: bool,
    pub yards: usize,
    pub yard_makers: usize,
    pub refineries: usize,
    pub harvesters: usize,
    pub alternate_income: bool,
    pub raiders_visible: usize,
    pub core_at_risk: bool,
    pub attack_members: usize,
    pub fighters: usize,
    pub fighting_points: i32,
    pub credits: i32,
    pub income_per_minute: Option<i32>,
    pub far_ore_stock: u32,
}

impl Signals {
    pub fn economy_ok_for_preparation(self) -> bool {
        self.yards > 0
            && self.refineries > 0
            && self.harvesters >= 2
            && !self.core_at_risk
            && self.raiders_visible == 0
            && (self.credits >= 6_500
                || self.income_per_minute.is_some_and(|rate| rate >= 1_200))
    }

    pub fn economy_ok(self) -> bool {
        (self.refineries > 0 && self.harvesters > 0) || self.alternate_income
    }

    pub fn can_expand(self) -> bool {
        !self.core_at_risk
            && self.yards > 0
            && self.refineries > 0
            && self.harvesters >= 2
            && self.fighters >= 6
            && self.far_ore_stock >= FAR_FIELD_STOCK
            && (self.income_per_minute.is_some_and(|rate| rate > 0)
                || self.credits >= 7_000)
    }

    pub fn should_expand_while_fighting(self) -> bool {
        self.can_expand()
            && (self.attack_members < ARMY_TO_ATTACK
                || (self.far_ore_stock >= FAR_FIELD_STOCK * 2
                    && self.fighters >= 8
                    && (self.credits >= 5_500
                        || self.income_per_minute.is_some_and(|rate| rate >= 1_800))))
    }
}

fn squared_distance(a: Cell, b: Cell) -> i64 {
    let dx = i64::from(a.0) - i64::from(b.0);
    let dy = i64::from(a.1) - i64::from(b.1);
    dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
}

/// Count only remembered ore outside every existing yard and refinery apron.
pub fn distant_ore_stock(
    known: &BTreeMap<Cell, u8>,
    yard_cells: &[Cell],
    refinery_cells: &[Cell],
) -> u32 {
    let yard_limit = i64::from(FAR_FROM_YARD_CELLS * FAR_FROM_YARD_CELLS);
    let refinery_limit = i64::from(FAR_FROM_REFINERY_CELLS * FAR_FROM_REFINERY_CELLS);
    known.iter()
        .filter(|(cell, _)| {
            yard_cells.iter().all(|anchor| squared_distance(**cell, *anchor) > yard_limit)
                && refinery_cells.iter().all(|anchor|
                    squared_distance(**cell, *anchor) > refinery_limit)
        })
        .fold(0u32, |total, (_, stage)|
            total.saturating_add(u32::from(*stage).saturating_add(1)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForceRecoveryChange {
    Entered { peak: i32, points: i32 },
    ExitedThreshold { peak: i32, points: i32, target: i32 },
    ExitedTimeout { peak: i32, points: i32, target: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectiveChange {
    pub before: Objective,
    pub after: Objective,
    pub force_recovery: Option<ForceRecoveryChange>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Director {
    objective: Objective,
    started_at: u64,
    initialized: bool,
    last_raid_at: Option<u64>,
    raided_now: bool,
    core_at_risk: bool,
    income_stable_since: Option<u64>,
    force_samples: VecDeque<(u64, i32)>,
    loss_recovery_since: Option<u64>,
    had_income_chain: bool,
    had_yard: bool,
    field_operation: bool,
}

impl Director {
    pub const fn objective(&self) -> Objective { self.objective }
    pub const fn initialized(&self) -> bool { self.initialized }

    pub fn may_expand(&self) -> bool {
        !self.core_at_risk && (!self.initialized || self.objective == Objective::ExpandOre)
    }

    pub fn recovering_income(&self) -> bool {
        self.initialized && self.objective == Objective::RecoverIncome
    }

    pub fn protecting_base(&self) -> bool {
        self.initialized && self.objective == Objective::HoldBase
    }

    pub const fn field_operation(&self) -> bool { self.field_operation }
    pub const fn rebuilding_force(&self) -> bool { self.loss_recovery_since.is_some() }

    pub fn recovering_under_fire(&self) -> bool {
        self.rebuilding_force() && self.under_attack_now()
    }

    pub fn recovery_spending(&self) -> bool {
        self.initialized
            && (self.core_at_risk
                || self.recovering_under_fire()
                || self.objective == Objective::RecoverYard
                || (self.had_income_chain && self.recovering_income()))
    }

    pub fn emergency_spending(&self, power_balance: i32, blackout: bool) -> bool {
        self.recovery_spending() || (power_balance < 0 && !blackout)
    }

    pub const fn under_attack_now(&self) -> bool { self.raided_now }
    pub const fn core_at_risk(&self) -> bool { self.core_at_risk }

    pub fn permits_build(&self, item: BuildPlanItem) -> bool {
        if !self.initialized { return true; }
        if self.core_at_risk || self.recovering_under_fire() {
            return matches!(item,
                BuildPlanItem::Power | BuildPlanItem::Refinery
                | BuildPlanItem::Barracks | BuildPlanItem::Weapons
                | BuildPlanItem::Support | BuildPlanItem::Repair);
        }
        match self.objective {
            Objective::RecoverYard | Objective::RecoverIncome => matches!(item,
                BuildPlanItem::Power | BuildPlanItem::Refinery
                | BuildPlanItem::Barracks | BuildPlanItem::Weapons
                | BuildPlanItem::Support),
            Objective::HoldBase => !matches!(item,
                BuildPlanItem::Superweapon | BuildPlanItem::SupportSuperweapon
                | BuildPlanItem::SpySatellite | BuildPlanItem::CloningVats
                | BuildPlanItem::RobotControl | BuildPlanItem::IndustrialPlant
                | BuildPlanItem::Purifier),
            Objective::ExpandOre => item != BuildPlanItem::RobotControl,
            Objective::RebuildArmy | Objective::Muster | Objective::PressAttack => true,
        }
    }

    fn observe_force(&mut self, now: u64, points: i32) -> Option<ForceRecoveryChange> {
        let mut recovery_change = None;
        if let Some(since) = self.loss_recovery_since {
            let elapsed = now.saturating_sub(since);
            let peak = self.force_samples.iter().map(|(_, value)| *value).max().unwrap_or(0);
            let target = recovery_target(peak);
            let exit = if elapsed >= MAX_RECOVERY_FRAMES {
                Some(ForceRecoveryChange::ExitedTimeout { peak, points, target })
            } else if elapsed >= MIN_RECOVERY_FRAMES && points >= target {
                Some(ForceRecoveryChange::ExitedThreshold { peak, points, target })
            } else {
                None
            };
            if let Some(change) = exit {
                self.loss_recovery_since = None;
                self.force_samples.clear();
                recovery_change = Some(change);
            } else {
                return None;
            }
        }

        while self.force_samples.front().is_some_and(|(at, _)|
            now.saturating_sub(*at) > FORCE_HISTORY_FRAMES)
        {
            self.force_samples.pop_front();
        }
        if self.force_samples.back().is_some_and(|(at, _)|
            now.saturating_sub(*at) < FORCE_SAMPLE_FRAMES)
        {
            return None;
        }
        let peak = self.force_samples.iter().map(|(_, value)| *value).max().unwrap_or(0);
        let entered = if peak >= 1_500
            && points.saturating_mul(100) < peak.saturating_mul(65)
            && peak.saturating_sub(points) >= 700
        {
            self.loss_recovery_since = Some(now);
            Some(ForceRecoveryChange::Entered { peak, points })
        } else {
            None
        };
        self.force_samples.push_back((now, points));
        recovery_change.or(entered)
    }

    /// Observe one host-projected frame. A directive changes immediately only
    /// for urgent recovery; ordinary changes wait out the minimum commitment.
    pub fn observe(&mut self, now: u64, signals: Signals) -> Option<ObjectiveChange> {
        self.observe_with_points(now,signals,Some(signals.fighting_points))
    }

    /// Missing or partial native force samples cannot create a zero-strength loss.
    pub fn observe_with_points(&mut self,now:u64,signals:Signals,points:Option<i32>)->Option<ObjectiveChange>{
        self.had_yard |= signals.yards > 0;
        self.field_operation = (signals.campaign || signals.field_without_builder)
            && !self.had_yard
            && signals.yards == 0;
        self.core_at_risk = signals.core_at_risk;
        self.raided_now = signals.raiders_visible > 0 || self.core_at_risk;
        if self.raided_now { self.last_raid_at = Some(now); }
        if signals.economy_ok() {
            self.had_income_chain = true;
            self.income_stable_since.get_or_insert(now);
        } else {
            self.income_stable_since = None;
        }
        let force_recovery = points.and_then(|p|self.observe_force(now,p));

        let threatened = self.raided_now || self.last_raid_at
            .is_some_and(|at| now.saturating_sub(at) < BASE_QUIET_FRAMES);
        let economy_recovered = self.income_stable_since
            .is_some_and(|at| now.saturating_sub(at) >= ECONOMY_STABLE_FRAMES);
        let desired = if signals.yards == 0 && !self.field_operation {
            Objective::RecoverYard
        } else if (!self.field_operation || self.had_income_chain || signals.refineries > 0)
            && (!signals.economy_ok() || !economy_recovered)
        {
            Objective::RecoverIncome
        } else if threatened {
            Objective::HoldBase
        } else if self.rebuilding_force() {
            Objective::RebuildArmy
        } else if signals.should_expand_while_fighting() {
            Objective::ExpandOre
        } else if signals.attack_members >= ARMY_TO_ATTACK {
            Objective::PressAttack
        } else {
            Objective::Muster
        };

        let urgent = desired == Objective::RebuildArmy
            || (matches!(desired,
                Objective::RecoverYard | Objective::RecoverIncome | Objective::HoldBase)
                && (desired == Objective::RecoverYard
                    || (desired == Objective::RecoverIncome && !signals.economy_ok())
                    || self.raided_now));
        if !self.initialized
            || (desired != self.objective
                && (urgent
                    || self.objective == Objective::RebuildArmy
                    || now.saturating_sub(self.started_at) >= MIN_DIRECTIVE_FRAMES))
        {
            let before = self.objective;
            self.objective = desired;
            self.started_at = now;
            self.initialized = true;
            if before != desired {
                return Some(ObjectiveChange { before, after: desired, force_recovery });
            }
        }
        None
    }
}
