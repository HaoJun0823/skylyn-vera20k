//! One-frame ordinary-attack fallback policy migrated from Legacy
//! `assist/fallback.rs`. It can recover only an explicitly supplied, presently
//! ready alternative after a different Attack winner was vetoed.

use std::collections::{BTreeMap, BTreeSet};

pub const MAX_ACTORS_REVIEWED: usize = 32;
pub const MAX_RECOVERED: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiptKind {
    Queued,
    Standing,
    Deferred,
    Refused,
    Suppressed,
}

impl ReceiptKind {
    const fn index(self) -> usize {
        match self {
            Self::Queued => 0,
            Self::Standing => 1,
            Self::Deferred => 2,
            Self::Refused => 3,
            Self::Suppressed => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupAttack {
    pub target: u64,
    pub source: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReceiptTotals {
    pub queued: u64,
    pub standing: u64,
    pub deferred: u64,
    pub refused: u64,
    pub suppressed: u64,
    pub no_receipt: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReceiptLedger {
    pending: BTreeMap<u64, (u64, BackupAttack)>,
    counts: [u64; 5],
    no_receipt: u64,
}

impl ReceiptLedger {
    /// Expire unacknowledged prior-frame proposals. Every 600 frames, return
    /// and reset the bounded audit window that Legacy logged.
    pub fn begin_frame(&mut self, now: u64) -> Option<ReceiptTotals> {
        let before = self.pending.len();
        self.pending.retain(|_, (at, _)| *at >= now);
        self.no_receipt = self.no_receipt
            .saturating_add((before.saturating_sub(self.pending.len())) as u64);
        if now % 600 != 0 { return None; }
        let totals = ReceiptTotals {
            queued: self.counts[0],
            standing: self.counts[1],
            deferred: self.counts[2],
            refused: self.counts[3],
            suppressed: self.counts[4],
            no_receipt: self.no_receipt,
        };
        self.counts = [0; 5];
        self.no_receipt = 0;
        Some(totals)
    }

    pub fn propose(&mut self, now: u64, actor: u64, alternative: BackupAttack) {
        self.pending.insert(actor, (now, alternative));
    }

    /// `received` contains only final Attack receipts from L2. A different
    /// target or frame cannot settle this proposal.
    pub fn observe(&mut self, now: u64, received: &[(u64, u64)], kind: ReceiptKind) -> usize {
        let mut settled = 0usize;
        for &(actor, target) in received {
            let Some((at, backup)) = self.pending.get(&actor).copied() else { continue; };
            if at != now || target != backup.target { continue; }
            self.pending.remove(&actor);
            self.counts[kind.index()] = self.counts[kind.index()].saturating_add(1);
            settled = settled.saturating_add(1);
        }
        settled
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviousGoal {
    Attack(u64),
    Other,
}

/// Host-resolved ownership, readiness, target, and safety facts for one
/// actor/alternative pair. Every positive native fact is required.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FallbackSafetyFacts {
    pub main_available: bool,
    pub in_service: bool,
    pub suicide: bool,
    pub irreplaceable: bool,
    pub engineer: bool,
    pub spy: bool,
    pub captures: bool,
    pub tracked_hold: bool,
    pub tracked_task: bool,
    pub safety_reserved: bool,
    pub joint_reserved: bool,
    pub asset_muster: bool,
    pub specialist_waypoint: bool,
    pub crate_claimed: bool,
    pub crate_returning: bool,
    pub superweapon_transition: bool,
    pub hand_controlled: bool,
    pub out_of_ammo: bool,
    pub factory_handoff: bool,
    pub current_ready_useful_shot: bool,

    pub target_visible: bool,
    pub target_hostile: bool,
    pub target_invulnerable: bool,
    pub engage_ready: bool,
    pub contributes: bool,
    pub can_hurt: bool,
    pub native_admits: bool,
    pub active_capture_prize: bool,
    pub protected_neutral: bool,
    pub controlled_friend: bool,
    pub unfavorable_trade: bool,
    pub capture_prize_nearby: bool,
    pub known_control_leg: bool,
    pub safe_attack_leg: bool,
    pub ready_battery_contact: bool,
}

impl FallbackSafetyFacts {
    pub const fn ready_safe(self) -> bool {
        self.main_available && !self.in_service && !self.suicide && !self.irreplaceable
            && !self.engineer && !self.spy && !self.captures && !self.tracked_hold
            && !self.tracked_task && !self.safety_reserved && !self.joint_reserved
            && !self.asset_muster && !self.specialist_waypoint && !self.crate_claimed
            && !self.crate_returning && !self.superweapon_transition
            && !self.hand_controlled && !self.out_of_ammo && !self.factory_handoff
            && !self.current_ready_useful_shot
            && self.target_visible && self.target_hostile && !self.target_invulnerable
            && self.engage_ready && self.contributes && self.can_hurt && self.native_admits
            && !self.active_capture_prize && !self.protected_neutral
            && !self.controlled_friend && !self.unfavorable_trade
            && !self.capture_prize_nearby && self.known_control_leg
            && (self.safe_attack_leg || self.ready_battery_contact)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FallbackAlternative {
    pub attack: BackupAttack,
    pub safety: FallbackSafetyFacts,
}

#[derive(Clone, Copy, Debug)]
pub struct FallbackActorReview<'a> {
    pub actor: u64,
    pub previous: Option<PreviousGoal>,
    pub occupied: bool,
    pub alternatives: &'a [FallbackAlternative],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FallbackSelection {
    pub examined: usize,
    pub recovered: Vec<(u64, BackupAttack)>,
}

fn can_replace(previous: Option<PreviousGoal>, occupied: bool, target: u64) -> bool {
    !occupied && matches!(previous, Some(PreviousGoal::Attack(old)) if old != target)
}

/// Review at most 32 actors in stable identity order and recover at most eight
/// alternatives. One actor can receive at most one second-chance proposal.
pub fn select_fallbacks(reviews: &[FallbackActorReview<'_>]) -> FallbackSelection {
    let mut ordered: Vec<_> = reviews.iter().collect();
    ordered.sort_by_key(|review| review.actor);
    let mut seen = BTreeSet::new();
    let mut result = FallbackSelection::default();
    for review in ordered {
        if !seen.insert(review.actor) { continue; }
        if result.examined >= MAX_ACTORS_REVIEWED
            || result.recovered.len() >= MAX_RECOVERED
        {
            break;
        }
        result.examined = result.examined.saturating_add(1);
        if let Some(alternative) = review.alternatives.iter().copied().find(|alternative|
            can_replace(review.previous, review.occupied, alternative.attack.target)
                && alternative.safety.ready_safe())
        {
            result.recovered.push((review.actor, alternative.attack));
        }
    }
    result
}
