//! Second-base viability and maker investment policy migrated from Legacy
//! `assist/expand.rs` and `assist/build.rs`. Site surveying and native orders
//! remain with the host.

pub const EXPAND_MIN_CREDITS: i32 = 4_000;
pub const EXPAND_FIRST_STRUCTURE: i32 = 200;
pub const SECOND_BASE_YARD_RESERVE: i32 = 800;
pub const SECOND_BASE_BANK_FRAMES: u64 = 1_800;
pub const SECOND_BASE_RETRY_FRAMES: u64 = 450;

/// Maker price plus the small first-structure cushion, with the Legacy
/// minimum preventing a very cheap custom maker from opening an underfunded base.
pub fn expansion_price(minimum_maker_price: Option<i32>) -> i32 {
    minimum_maker_price.unwrap_or(EXPAND_MIN_CREDITS)
        .saturating_add(EXPAND_FIRST_STRUCTURE)
        .max(EXPAND_MIN_CREDITS / 2)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExpansionWorthFacts {
    pub emergency_spending: bool,
    pub under_attack: bool,
    pub recovering_income: bool,
    pub recovering_under_fire: bool,
    pub mobilizing: bool,
    pub power_blackout: bool,
    pub power_balance_negative: bool,
    pub yard_stands: bool,
    pub owns_yard_maker: bool,
    pub initialized: bool,
    pub director_allows_expansion: bool,
    pub income_rate: Option<i32>,
    pub credits: i32,
    pub expansion_price: i32,
    pub refineries: usize,
    pub harvesters: usize,
    pub home_defense_points: i32,
    pub required_front_points: i32,
    pub safe_expansion_ore_stock: u32,
    pub yard_type_available: bool,
}

/// Whether an expansion is useful even before asking whether the wallet can
/// pay. Initialized brains require an operating mining base, sufficient home
/// defense, safe ore away from existing yards/refineries, and either director
/// approval, 1800 income/minute, or enough credits for the full expansion.
pub fn expansion_is_worth_saving_for(f: ExpansionWorthFacts) -> bool {
    if f.emergency_spending
        || f.under_attack
        || f.recovering_income
        || f.recovering_under_fire
        || f.mobilizing
        || f.power_blackout
        || f.power_balance_negative
        || !f.yard_stands
        || f.owns_yard_maker
    {
        return false;
    }
    if f.initialized {
        let viable = f.director_allows_expansion
            || f.income_rate.is_some_and(|rate| rate >= 1_800)
            || f.credits >= f.expansion_price;
        if !viable
            || f.refineries == 0
            || f.harvesters == 0
            || f.home_defense_points < f.required_front_points
            || f.safe_expansion_ore_stock == 0
        {
            return false;
        }
    }
    f.yard_type_available
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MakerPurchaseFacts {
    pub expansion_worth_saving_for: bool,
    pub map_extent_known: bool,
    pub reachable_deploy_site: bool,
    pub free_credits: i32,
    pub expansion_price: i32,
}

/// Mirrors `wants_a_maker`: unknown maps do not become a refusal, but a known
/// map without a reachable expansion plot does.
pub fn wants_a_maker(f: MakerPurchaseFacts) -> bool {
    f.expansion_worth_saving_for
        && (!f.map_extent_known || f.reachable_deploy_site)
        && f.free_credits >= f.expansion_price
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YardMakerCandidate {
    pub type_id: i64,
    pub price: i32,
    pub in_production: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YardMakerSupportCandidate {
    pub type_id: i64,
    pub price: i32,
    pub native_legal: bool,
    pub producer_available: bool,
    pub power_deficit: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YardMakerSupportPrerequisite {
    pub type_id: i64,
    pub already_owned: bool,
    pub native_can_build: bool,
    pub producer_available: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YardMakerSupportMaker<'a> {
    /// The host has resolved Vehicle category, `makes_a_yard`, own-yard
    /// ownership, and the maker's non-No native class-list admission.
    pub eligible_maker: bool,
    /// Prerequisites are in the maker's native `Prerequisite=` order.
    pub prerequisites: &'a [YardMakerSupportPrerequisite],
}

/// Select the first missing, currently buildable prerequisite for the first
/// eligible yard maker in native vehicle order. A usable maker makes support
/// construction unnecessary, matching Legacy `yard_maker_support`.
pub fn choose_yard_maker_support(
    usable_maker_exists: bool,
    makers: &[YardMakerSupportMaker<'_>],
) -> Option<i64> {
    if usable_maker_exists { return None; }
    makers.iter().filter(|maker| maker.eligible_maker).find_map(|maker| {
        maker.prerequisites.iter().find(|candidate| {
            !candidate.already_owned
                && candidate.native_can_build
                && candidate.producer_available
        }).map(|candidate| candidate.type_id)
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SecondBaseContext {
    pub now: u64,
    pub emergency_spending: bool,
    pub power_blackout: bool,
    pub mobilizing: bool,
    pub under_attack: bool,
    pub recovering_income: bool,
    pub recovering_under_fire: bool,
    pub quality_reserve: i32,
    pub owns_power: bool,
    pub owns_barracks: bool,
    pub owns_weapons_factory: bool,
    pub power_deficit: bool,
    pub local_air_emergency: bool,
    /// Result of `expansion_is_worth_saving_for`, before map/site admission.
    pub expansion_worth_saving_for: bool,
    pub map_extent_known: bool,
    pub reachable_expansion_site: bool,
    pub building_queue_busy: bool,
    pub vehicle_queue_busy: bool,
    pub vehicle_request_pending: bool,
    pub free_after_commitment: i32,
    pub income_rate: Option<i32>,
    pub expansion_price: i32,
}

impl SecondBaseContext {
    fn admitted(self) -> bool {
        !self.emergency_spending
            && !self.power_blackout
            && !self.mobilizing
            && !self.under_attack
            && !self.recovering_income
            && !self.recovering_under_fire
            && self.quality_reserve <= 0
            && self.owns_power
            && self.owns_barracks
            && self.owns_weapons_factory
            && !self.power_deficit
            && !self.local_air_emergency
            && self.expansion_worth_saving_for
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecondBaseAction {
    Declined,
    BuildMakerPrerequisite { type_id: i64 },
    PurchaseMaker { type_id: i64, price: i32, required_cash: i32 },
    SaveForMaker { type_id: i64, required_cash: i32, reserve: i32 },
}

/// Stateful appointment owned by the expansion policy. Repeated frames for a
/// maker never extend its original two-minute deadline; failed/interrupted
/// saving observes a 450-frame retry gap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExpansionBank {
    pub target: Option<(i64, u64)>,
    pub retry_after: u64,
}

impl ExpansionBank {
    pub fn active(&self, now: u64) -> Option<i64> {
        self.target.filter(|(_, until)| now < *until).map(|(id, _)| id)
    }

    pub fn clear(&mut self) { self.target = None; }

    pub fn interrupt(&mut self, now: u64) {
        if self.target.take().is_some() {
            self.retry_after = self.retry_after.max(now.saturating_add(SECOND_BASE_RETRY_FRAMES));
        }
    }

    fn hold_income(&mut self, now: u64, id: i64, free: i32, price: i32,
        income: Option<i32>, waiting: bool) -> i32 {
        if free >= price && !waiting {
            self.clear();
            return 0;
        }
        if let Some((selected, until)) = self.target {
            if selected != id || now >= until {
                self.interrupt(now);
                return 0;
            }
        }
        if free < price && !income.is_some_and(|rate| rate > 0
            && i64::from(price) - i64::from(free) <= i64::from(rate) * 2)
        {
            self.interrupt(now);
            return 0;
        }
        if now < self.retry_after { return 0; }
        if self.target.is_none() {
            self.target = Some((id, now.saturating_add(SECOND_BASE_BANK_FRAMES)));
        }
        price.max(0)
    }

    /// Settle a purchase proposal only after the native queue reports whether
    /// it accepted the maker. A failed attempt uses the ordinary retry delay.
    pub fn settle_purchase(&mut self, now: u64, accepted: bool) {
        if accepted { self.clear(); } else { self.interrupt(now); }
    }
}

/// Full pure choice for Legacy `invest_second_base`. The adapter resolves the
/// yard maker/support prerequisite and the ore-side deployment site, then
/// applies queue and research-bank effects after native submission.
pub fn invest_second_base(
    bank: &mut ExpansionBank,
    context: SecondBaseContext,
    maker: Option<YardMakerCandidate>,
    support: Option<YardMakerSupportCandidate>,
) -> SecondBaseAction {
    if !context.admitted() {
        bank.interrupt(context.now);
        return SecondBaseAction::Declined;
    }
    let Some(maker) = maker else {
        let prerequisite = (!context.building_queue_busy).then_some(support).flatten()
            .filter(|candidate| candidate.native_legal
                && candidate.producer_available
                && candidate.price <= context.free_after_commitment
                && !candidate.power_deficit);
        bank.interrupt(context.now);
        return prerequisite.map_or(SecondBaseAction::Declined, |candidate|
            SecondBaseAction::BuildMakerPrerequisite { type_id: candidate.type_id });
    };
    if maker.in_production {
        bank.clear();
        return SecondBaseAction::Declined;
    }
    let price = maker.price.max(1);
    let required_cash = price.saturating_add(SECOND_BASE_YARD_RESERVE);
    let waiting = context.vehicle_queue_busy || context.vehicle_request_pending;
    if !super::finance::can_save_for(context.free_after_commitment, required_cash, context.income_rate) {
        bank.interrupt(context.now);
        return SecondBaseAction::Declined;
    }
    // Buying and saving use the same ore-side site predicate. The budget
    // presented to `wants_a_maker` includes the maker threshold so it tests
    // site/expansion value rather than requiring the wallet to already hold it.
    if !wants_a_maker(MakerPurchaseFacts {
        expansion_worth_saving_for: context.expansion_worth_saving_for,
        map_extent_known: context.map_extent_known,
        reachable_deploy_site: context.reachable_expansion_site,
        free_credits: required_cash.max(context.expansion_price),
        expansion_price: context.expansion_price,
    }) {
        bank.interrupt(context.now);
        return SecondBaseAction::Declined;
    }
    if context.free_after_commitment >= required_cash && !waiting {
        return SecondBaseAction::PurchaseMaker { type_id: maker.type_id, price, required_cash };
    }
    let reserve = bank.hold_income(context.now, maker.type_id, context.free_after_commitment,
        required_cash, context.income_rate, waiting);
    if reserve == 0 { return SecondBaseAction::Declined; }
    SecondBaseAction::SaveForMaker { type_id: maker.type_id, required_cash, reserve }
}

#[cfg(test)]
mod yard_maker_support_tests {
    use super::*;

    #[test]
    fn support_selector_keeps_maker_and_prerequisite_order() {
        let first_maker_reqs = [
            YardMakerSupportPrerequisite {
                type_id: 10, already_owned: true, native_can_build: true,
                producer_available: true,
            },
            YardMakerSupportPrerequisite {
                type_id: 11, already_owned: false, native_can_build: false,
                producer_available: true,
            },
            YardMakerSupportPrerequisite {
                type_id: 12, already_owned: false, native_can_build: true,
                producer_available: true,
            },
            YardMakerSupportPrerequisite {
                type_id: 13, already_owned: false, native_can_build: true,
                producer_available: true,
            },
        ];
        let later_maker_reqs = [YardMakerSupportPrerequisite {
            type_id: 20, already_owned: false, native_can_build: true,
            producer_available: true,
        }];
        let makers = [
            YardMakerSupportMaker { eligible_maker: false, prerequisites: &later_maker_reqs },
            YardMakerSupportMaker { eligible_maker: true, prerequisites: &first_maker_reqs },
            YardMakerSupportMaker { eligible_maker: true, prerequisites: &later_maker_reqs },
        ];
        assert_eq!(choose_yard_maker_support(false, &makers), Some(12));
        assert_eq!(choose_yard_maker_support(true, &makers), None);
    }

    #[test]
    fn support_selector_needs_a_buildable_prerequisite_and_eligible_maker() {
        let blocked = [
            YardMakerSupportPrerequisite {
                type_id: 1, already_owned: false, native_can_build: true,
                producer_available: false,
            },
            YardMakerSupportPrerequisite {
                type_id: 2, already_owned: false, native_can_build: false,
                producer_available: true,
            },
        ];
        let makers = [YardMakerSupportMaker {
            eligible_maker: false, prerequisites: &blocked,
        }];
        assert_eq!(choose_yard_maker_support(false, &makers), None);
    }
}
