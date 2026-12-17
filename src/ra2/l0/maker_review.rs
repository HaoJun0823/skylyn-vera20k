//! Pure MCV expansion appointment review migrated from
//! `legacy/vera20k/src/sim/strategy/assist/site_risk.rs::review_makers`.
//!
//! The host supplies observed safety verdicts and applies the returned state
//! changes/orders. This module never reads hidden entities or issues commands.

use super::site_risk::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MakerGoal {
    Deploy,
    Move(Cell),
    Stop,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EscapeCandidate {
    pub cell: Cell,
    pub exposure: usize,
    pub distance_to_rear: i32,
    pub ring: i32,
    /// True only after playfield, terrain, movement-zone and route checks.
    pub reachable_and_safe: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MakerReviewInput {
    pub tick: u64,
    pub maker_cell: Cell,
    pub journey: Option<Cell>,
    pub journey_site_safe: bool,
    pub proposed: Option<MakerGoal>,
    pub proposed_move_route_safe: bool,
    pub proposed_site_safe: bool,
    pub proposed_is_blocked: bool,
    pub native_destination: Option<Cell>,
    pub native_move_route_safe: bool,
    pub native_site_safe: bool,
    pub native_is_blocked: bool,
    pub exposed: bool,
    pub retry_after: Option<u64>,
    pub rear: Cell,
    pub escape_candidates: Vec<EscapeCandidate>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MakerReviewDecision {
    pub invalidate_probe: bool,
    pub clear_journey: bool,
    pub clear_obstruction: bool,
    pub clear_yard_commit: bool,
    pub blocked_site: Option<(Cell, u64)>,
    pub cancel_tracked_task: bool,
    pub remove_actor_orders: bool,
    pub remove_actor_attachments: bool,
    pub retry_at: Option<u64>,
    pub replacement: Option<MakerGoal>,
    pub allow_disengagement: bool,
}

pub fn review(input: &MakerReviewInput) -> MakerReviewDecision {
    let journey = input.journey;
    let plot_bad = journey.is_some() && !input.journey_site_safe;

    let move_bad = |cell: Cell, route_safe: bool, site_safe: bool, blocked: bool| {
        !route_safe
            || (plot_bad && journey == Some(cell))
            || (blocked && !site_safe)
            || (input.exposed && cell == input.maker_cell)
    };

    let native_bad = input.native_destination.is_some_and(|cell|
        move_bad(cell, input.native_move_route_safe, input.native_site_safe, input.native_is_blocked));

    let proposed_bad = input.proposed.is_some_and(|goal| match goal {
        MakerGoal::Deploy => !input.proposed_site_safe,
        MakerGoal::Move(cell) => move_bad(cell, input.proposed_move_route_safe,
            input.proposed_site_safe, input.proposed_is_blocked),
        MakerGoal::Stop => false,
        MakerGoal::Other => true,
    });

    let safe_next = !proposed_bad
        && matches!(input.proposed, Some(MakerGoal::Move(cell)) if cell != input.maker_cell);
    let safe_native = !native_bad
        && input.native_destination.is_some_and(|cell| cell != input.maker_cell);

    if !plot_bad && !native_bad && !proposed_bad
        && (!input.exposed || safe_next || safe_native) {
        return MakerReviewDecision::default();
    }

    let mut decision = MakerReviewDecision {
        invalidate_probe: plot_bad || proposed_bad || native_bad,
        clear_journey: plot_bad || proposed_bad || native_bad,
        clear_obstruction: plot_bad || proposed_bad || native_bad,
        clear_yard_commit: plot_bad || proposed_bad || native_bad,
        blocked_site: journey.filter(|_| plot_bad)
            .map(|cell| (cell, input.tick.saturating_add(600))),
        ..MakerReviewDecision::default()
    };

    // A newly proposed safe escape supersedes the old task without cancelling
    // that safe movement. This mirrors the legacy early continue.
    if safe_next {
        return decision;
    }

    decision.cancel_tracked_task = true;
    decision.remove_actor_orders = true;
    decision.remove_actor_attachments = true;

    let due = input.retry_after.is_none_or(|at| input.tick >= at);
    if due {
        decision.retry_at = Some(input.tick.saturating_add(60));
    }

    // An already safe native destination is retained after the old task is
    // invalidated; do not replace it with an unnecessary stop.
    if safe_native {
        return decision;
    }

    let best = if input.exposed && due {
        input.escape_candidates.iter()
            .filter(|candidate| candidate.reachable_and_safe)
            .min_by_key(|candidate| (
                candidate.exposure,
                candidate.distance_to_rear,
                -candidate.ring,
                candidate.cell,
            ))
            .map(|candidate| MakerGoal::Move(candidate.cell))
    } else {
        None
    };

    decision.replacement = best.or_else(|| {
        native_bad.then_some(MakerGoal::Stop)
    });
    decision.allow_disengagement = decision.replacement.is_some();
    decision
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> MakerReviewInput {
        MakerReviewInput {
            tick: 100,
            maker_cell: (10, 10),
            journey: Some((40, 40)),
            journey_site_safe: false,
            proposed: Some(MakerGoal::Move((40, 40))),
            proposed_move_route_safe: true,
            proposed_site_safe: false,
            proposed_is_blocked: false,
            native_destination: Some((40, 40)),
            native_move_route_safe: true,
            native_site_safe: false,
            native_is_blocked: false,
            exposed: false,
            retry_after: None,
            rear: (0, 10),
            escape_candidates: Vec::new(),
        }
    }

    #[test]
    fn unsafe_journey_is_blocked_for_600_ticks_and_native_order_stopped() {
        let decision = review(&input());
        assert_eq!(decision.blocked_site, Some(((40, 40), 700)));
        assert!(decision.invalidate_probe);
        assert!(decision.clear_journey);
        assert!(decision.cancel_tracked_task);
        assert_eq!(decision.replacement, Some(MakerGoal::Stop));
        assert!(decision.allow_disengagement);
        assert_eq!(decision.retry_at, Some(160));
    }

    #[test]
    fn safe_new_move_is_preserved_without_cancelling_it() {
        let mut facts = input();
        facts.proposed = Some(MakerGoal::Move((20, 10)));
        facts.proposed_move_route_safe = true;
        facts.proposed_site_safe = true;
        facts.native_destination = None;
        facts.exposed = true;
        let decision = review(&facts);
        assert!(decision.clear_journey);
        assert!(!decision.cancel_tracked_task);
        assert!(!decision.remove_actor_orders);
        assert_eq!(decision.replacement, None);
    }

    #[test]
    fn safe_native_destination_survives_review() {
        let mut facts = input();
        facts.native_destination = Some((20, 10));
        facts.native_move_route_safe = true;
        facts.native_site_safe = true;
        facts.proposed = None;
        facts.exposed = true;
        let decision = review(&facts);
        assert!(decision.cancel_tracked_task);
        assert_eq!(decision.replacement, None);
    }

    #[test]
    fn exposed_maker_chooses_lowest_exposure_then_rear_distance() {
        let mut facts = input();
        facts.journey = None;
        facts.proposed = None;
        facts.native_destination = None;
        facts.exposed = true;
        facts.escape_candidates = vec![
            EscapeCandidate { cell: (14, 10), exposure: 1, distance_to_rear: 14,
                ring: 4, reachable_and_safe: true },
            EscapeCandidate { cell: (12, 10), exposure: 0, distance_to_rear: 12,
                ring: 2, reachable_and_safe: true },
            EscapeCandidate { cell: (8, 10), exposure: 0, distance_to_rear: 8,
                ring: 2, reachable_and_safe: false },
        ];
        let decision = review(&facts);
        assert_eq!(decision.replacement, Some(MakerGoal::Move((12, 10))));
        assert!(decision.allow_disengagement);
    }

    #[test]
    fn cooldown_suppresses_escape_and_retry_refresh() {
        let mut facts = input();
        facts.journey = None;
        facts.proposed = None;
        facts.native_destination = None;
        facts.exposed = true;
        facts.retry_after = Some(120);
        facts.escape_candidates.push(EscapeCandidate {
            cell: (12, 10), exposure: 0, distance_to_rear: 12,
            ring: 2, reachable_and_safe: true,
        });
        let decision = review(&facts);
        assert_eq!(decision.retry_at, None);
        assert_eq!(decision.replacement, None);
    }

    #[test]
    fn already_dangerous_native_destination_is_stopped_even_during_cooldown() {
        let mut facts = input();
        facts.retry_after = Some(120);
        facts.exposed = false;
        let decision = review(&facts);
        assert_eq!(decision.retry_at, None);
        assert_eq!(decision.replacement, Some(MakerGoal::Stop));
    }
}
