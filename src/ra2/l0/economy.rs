//! Shared economic evidence. No task creation or spending occurs here.
use super::{investment::{LineWork, running_cost, funded_capacity}, ore::{Targets, targets}};
use crate::core::Fact;

#[derive(Clone, Debug)]
pub struct EconomyFacts {
    pub reachable_stock: Fact<u32>,
    pub mean_haul_distance: Fact<u32>,
    pub refineries: Fact<usize>,
}

pub fn ore_demand(facts: &EconomyFacts) -> Fact<Targets> {
    match (facts.reachable_stock.known(), facts.mean_haul_distance.known(), facts.refineries.known()) {
        (Some(&stock), Some(&distance), Some(&refineries)) => Fact::Known(targets(stock, distance, refineries)),
        _ => Fact::Unknown,
    }
}

#[derive(Clone, Debug)]
pub struct CapacityFacts {
    pub free_credits: Fact<i32>,
    pub facility_price: Fact<i32>,
    pub unit_price: Fact<i32>,
    pub before_duration: Fact<i32>,
    pub after_duration: Fact<i32>,
    pub spending_per_minute: Fact<i32>,
    pub income_per_minute: Fact<i32>,
}
/// A recommendation is not a permission or a strategic decision.
pub fn additional_capacity(work: &LineWork, f: &CapacityFacts) -> Fact<bool> {
    if !work.saturated() { return Fact::Unknown; }
    let (Some(&cash), Some(&price), Some(&unit), Some(&before), Some(&after), Some(&burn), Some(&income)) =
        (f.free_credits.known(), f.facility_price.known(), f.unit_price.known(),
         f.before_duration.known(), f.after_duration.known(), f.spending_per_minute.known(),
         f.income_per_minute.known()) else { return Fact::Unknown; };
    if price <= 0 || unit <= 0 || before <= 0 || after <= 0 { return Fact::Unknown; }
    Fact::Known(running_cost(before, after, unit)
        .is_some_and(|extra| funded_capacity(cash, price, unit, extra, burn, Some(income))))
}

/// Legacy foundation reserve: protect the first tech stage's truck and armour
/// budget. Saturating arithmetic avoids overflow on malformed/extreme prices.
pub fn foundation_reserve(truck: i32, armour: i32, urgent: bool) -> i32 {
    if urgent {
        truck.saturating_add(armour)
    } else {
        truck.saturating_mul(2).saturating_add(armour.saturating_mul(3))
    }
}

/// Projection used by the Legacy harvester reserve. `served` means the
/// existing harvester demand is already met. The first legal gatherer with a
/// producer reserves its non-negative current price; otherwise reserve zero.
pub fn harvester_reserve(
    served: bool,
    candidates: &[(bool, bool, i32)],
) -> i32 {
    if served { return 0; }
    candidates.iter()
        .find(|(resource_gatherer, producer_available, _)| *resource_gatherer && *producer_available)
        .map_or(0, |(_, _, cost)| (*cost).max(0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryPriceFacts {
    pub price: i32,
    pub credits: i32,
    /// `Some(rate <= 0)` is required to prove that recurring income cannot
    /// fund the purchase; unknown income preserves the ordinary hold.
    pub income_rate: Option<i32>,
    pub operating_ore_chain: bool,
    pub ares_or_form_enabled: bool,
    pub pending_production_commands: bool,
    pub live_recurring_cash_source: bool,
    pub cash_startup_under_construction: bool,
    pub live_deployed_miner_or_bay_source: bool,
    pub pending_recovery_product: bool,
    /// Only the hidden queue tail is ambiguous: the census already reports
    /// each native line head and ready item.
    pub queued_tail_nonempty: bool,
    pub restoring_type_in_production: bool,
}

/// Proves a refinery-price recovery path is currently unfundable. This does
/// not predict future captures, trigger rewards, or upgrade income.
pub fn recovery_price_unfundable(f: RecoveryPriceFacts) -> bool {
    if f.price <= 0
        || f.credits >= f.price
        || !f.income_rate.is_some_and(|rate| rate <= 0)
        || f.operating_ore_chain
        || f.ares_or_form_enabled
        || f.pending_production_commands
        || f.live_recurring_cash_source
        || f.cash_startup_under_construction
        || f.live_deployed_miner_or_bay_source
        || f.pending_recovery_product
    {
        return false;
    }
    !f.queued_tail_nonempty || !f.restoring_type_in_production
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadyRefineryBlock {
    pub exhausted_for_900_ticks: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RefineryRecoveryFacts {
    pub free_credits: i32,
    pub first_bay_tech_excluded: bool,
    pub pending_production_commands: bool,
    pub long_exhausted_site_job_exists: bool,
    pub income_known_nonpositive: bool,
    pub affordable_preferred_bay_not_tech_excluded: bool,
    pub bay_already_requested: bool,
    pub ready_bays: Vec<ReadyRefineryBlock>,
    pub bay_in_production: bool,
    pub minimum_available_bay_proven_unfundable: bool,
    pub unrelated_ready_site_exhausted: Option<i32>,
    pub yard_reserve: i32,
}

/// Amount of the ordinary wallet that remains held for a first refinery.
/// `free_credits` is already net of paid commitments. The adapter supplies
/// the native ready queue, site-search age, legal candidate prices, and
/// restore-income evidence used by the proof.
pub fn refinery_recovery_hold(f: &RefineryRecoveryFacts) -> i32 {
    let all = f.free_credits.max(0);
    if f.first_bay_tech_excluded { return 0; }
    if f.pending_production_commands { return all; }
    if !f.long_exhausted_site_job_exists
        && (!f.income_known_nonpositive || f.affordable_preferred_bay_not_tech_excluded)
    {
        return all;
    }
    if f.bay_already_requested { return all; }
    if !f.ready_bays.is_empty() {
        return if f.ready_bays.iter().all(|ready| ready.exhausted_for_900_ticks) {
            0
        } else {
            all
        };
    }
    if f.bay_in_production { return all; }
    if f.minimum_available_bay_proven_unfundable { return 0; }
    if let Some(price) = f.unrelated_ready_site_exhausted {
        return price.max(0)
            .saturating_sub(f.yard_reserve.max(0))
            .min(all);
    }
    all
}


#[cfg(test)]
mod legacy_reserve_tests {
    use super::*;

    #[test]
    fn foundation_reserve_matches_legacy_urgent_and_normal_multipliers() {
        assert_eq!(foundation_reserve(1400, 700, true), 2100);
        assert_eq!(foundation_reserve(1400, 700, false), 4900);
        assert_eq!(foundation_reserve(i32::MAX, i32::MAX, false), i32::MAX);
    }

    #[test]
    fn harvester_reserve_uses_first_eligible_gatherer_and_nonnegative_cost() {
        assert_eq!(harvester_reserve(false, &[
            (true, false, 1200), (false, true, 900),
            (true, true, 1400), (true, true, 1600),
        ]), 1400);
        assert_eq!(harvester_reserve(true, &[(true, true, 1400)]), 0);
        assert_eq!(harvester_reserve(false, &[(true, true, -50)]), 0);
    }
}
