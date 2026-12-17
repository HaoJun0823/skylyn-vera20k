//! Persistent campaign discipline migrated from Legacy `assist/campaign.rs`.
//! This director decides when a coherent main force may be spent and when a
//! bounded artillery preparation may exist. It never issues movement or fire.

use std::collections::BTreeMap;

pub type Cell = (u16, u16);
pub type OpponentId = u64;
pub type TargetId = u64;

pub const INTEL_LIFETIME: u64 = 5_400;
pub const INTEL_SAMPLE_FRAMES: u64 = 90;
pub const KNOWN_OPPONENT_FRAMES: u64 = 1_800;
pub const CONTAIN_FRAMES: u64 = 180;
pub const STOCKPILE_LIMIT: u64 = 3_600;
pub const REFIT_FRAMES: u64 = 600;
pub const MIN_COMMIT_FIGHTERS: usize = 7;
pub const PREPARATION_LIMIT: u64 = 900;
pub const PREPARATION_RETRY: u64 = 1_200;
pub const PRESSURE_SAMPLE_FRAMES: u64 = 90;
pub const PRESSURE_CONTINUITY_FRAMES: u64 = 180;
pub const FRONT_CHANGE_CELLS: i32 = 16;
pub const COHERENCE_CELLS: i32 = 20;

fn squared_distance(a: Cell, b: Cell) -> i64 {
    let dx = i64::from(a.0) - i64::from(b.0);
    let dy = i64::from(a.1) - i64::from(b.1);
    dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
}

fn cell_distance(a: Cell, b: Cell) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Contest,
    Contain,
    Stockpile,
    Commit,
    Refit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Route {
    #[default]
    Mass,
    Quality,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpponentSightings {
    pub last_seen: u64,
    pub last_miner_seen: Option<u64>,
    pub last_defense_seen: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpponentReport {
    pub house: OpponentId,
    pub miner: bool,
    pub operational_defense: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    pub has_known_opponent: bool,
    pub economy_works: bool,
    pub economy_surplus: bool,
    pub emergency: bool,
    pub attack_members: usize,
    pub coherent_members: usize,
    pub attack_points: i32,
    pub live_batteries: usize,
    pub can_standoff: bool,
    pub advanced_available: bool,
}

pub fn commitment_size(picture: Picture) -> usize {
    let base = if picture.live_batteries == 0 {
        11
    } else {
        14usize.saturating_add(picture.live_batteries.min(4).saturating_mul(3))
    };
    let with_artillery = if picture.can_standoff {
        base.saturating_sub(4)
    } else {
        base
    };
    if picture.economy_surplus {
        with_artillery.min(28)
    } else {
        with_artillery.min(12)
    }
}

pub fn can_commit(picture: Picture, wanted: usize, waited: u64) -> bool {
    if picture.attack_members < MIN_COMMIT_FIGHTERS
        || picture.coherent_members < MIN_COMMIT_FIGHTERS
    {
        return false;
    }
    (picture.attack_members >= wanted
        && picture.coherent_members >= wanted.saturating_sub(2)
        && picture.attack_points >= 2_500)
        || (waited >= STOCKPILE_LIMIT
            && picture.coherent_members >= MIN_COMMIT_FIGHTERS
            && picture.attack_points >= 2_500)
}

/// Count the active fist near the fighter closest to the remembered target.
/// If no target is remembered, use the first stable host-projected member.
pub fn coherent_members(fighters: &[Cell], remembered_target: Option<Cell>) -> usize {
    let centre = remembered_target
        .and_then(|target| fighters.iter().copied()
            .min_by_key(|cell| squared_distance(*cell, target)))
        .or_else(|| fighters.first().copied());
    centre.map_or(0, |centre| fighters.iter()
        .filter(|cell| squared_distance(**cell, centre)
            <= i64::from(COHERENCE_CELLS * COHERENCE_CELLS))
        .count())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preparation {
    pub target: TargetId,
    pub front: Cell,
    pub rally: Cell,
    pub guns_wanted: usize,
    pub began: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PressureSample {
    target: TargetId,
    hp: i32,
    points: i32,
    at: u64,
}

pub fn local_superiority(screen: usize, points: i32, enemy: i32, ready: usize) -> bool {
    screen >= 4
        && points >= 2_400
        && i64::from(points) >= 2_i64.saturating_mul(i64::from(enemy.max(0)))
        && ready >= 2
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PreparationGate {
    pub allowed: bool,
    pub campaign: bool,
    pub forces_enabled: bool,
    pub economy_ready: bool,
    pub blackout: bool,
    pub front: Option<Cell>,
    /// Current positive proof that an already prepared target still exists,
    /// is observed, and is hostile. It is ignored when no preparation exists.
    pub prepared_target_valid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PressureContact {
    pub target: TargetId,
    pub hp: i32,
    pub strength: i32,
    pub site: Cell,
    pub rally: Cell,
    pub screen: usize,
    pub points: i32,
    pub enemy_points: i32,
    pub ready_shooters: usize,
    pub serious_threat: bool,
    pub armed_guns: usize,
    /// The host computes this around an existing preparation's frozen rally,
    /// otherwise around `rally` above.
    pub coherent_guns: usize,
    pub legal_siege_available: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreparationEndReason {
    Interrupted,
    Deadline,
    LostTarget,
    FrontChanged,
    NoSafePressure,
    PressureLost,
    CohortReady,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreparationChange {
    Began(Preparation),
    Ended { preparation: Preparation, reason: PreparationEndReason },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CampaignFrame<'a> {
    pub strategic_emergency: bool,
    pub raiders_visible: usize,
    pub yards: usize,
    pub refineries: usize,
    pub harvesters: usize,
    pub income_per_minute: Option<i32>,
    pub credits: i32,
    pub attack_points: i32,
    pub fighter_cells: &'a [Cell],
    pub remembered_target: Option<Cell>,
    pub live_batteries: usize,
    pub can_standoff: bool,
    pub advanced_available: bool,
    pub reports: &'a [OpponentReport],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhaseChange {
    pub before: Phase,
    pub after: Phase,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Campaign {
    phase: Phase,
    route: Route,
    since: u64,
    initialized: bool,
    wanted: usize,
    committed_points: i32,
    observed_at: Option<u64>,
    sightings: BTreeMap<OpponentId, OpponentSightings>,
    pressure: Option<PressureSample>,
    preparation: Option<Preparation>,
    prepare_after: u64,
    pressure_at: Option<u64>,
}

impl Campaign {
    pub const fn phase(&self) -> Phase { self.phase }
    pub const fn route(&self) -> Route { self.route }
    pub const fn wanted(&self) -> usize { self.wanted }
    pub const fn committed_points(&self) -> i32 { self.committed_points }
    pub const fn preparation(&self) -> Option<Preparation> { self.preparation }
    pub const fn prepare_after(&self) -> u64 { self.prepare_after }
    pub fn sightings(&self) -> &BTreeMap<OpponentId, OpponentSightings> { &self.sightings }

    pub fn prefer_quality(&self) -> bool {
        matches!(self.phase, Phase::Stockpile | Phase::Commit)
            && self.route == Route::Quality
    }

    fn end_preparation(
        &mut self,
        now: u64,
        reason: PreparationEndReason,
    ) -> Option<PreparationChange> {
        let preparation = self.preparation.take()?;
        self.prepare_after = now.saturating_add(PREPARATION_RETRY);
        Some(PreparationChange::Ended { preparation, reason })
    }

    /// Sample a bounded preparation window. `contact` contains only current,
    /// safe, legal pressure facts already checked by the host.
    pub fn observe_preparation(
        &mut self,
        now: u64,
        gate: PreparationGate,
        contact: Option<PressureContact>,
    ) -> Option<PreparationChange> {
        if !gate.allowed
            || gate.campaign
            || !gate.forces_enabled
            || !gate.economy_ready
            || gate.blackout
            || gate.front.is_none()
        {
            self.pressure = None;
            return self.end_preparation(now, PreparationEndReason::Interrupted);
        }

        if let Some(preparation) = self.preparation {
            let reason = if now.saturating_sub(preparation.began) >= PREPARATION_LIMIT {
                Some(PreparationEndReason::Deadline)
            } else if !gate.prepared_target_valid {
                Some(PreparationEndReason::LostTarget)
            } else if gate.front.is_some_and(|front|
                cell_distance(front, preparation.front) > FRONT_CHANGE_CELLS)
            {
                Some(PreparationEndReason::FrontChanged)
            } else {
                None
            };
            if let Some(reason) = reason {
                return self.end_preparation(now, reason);
            }
        }

        if self.pressure_at.is_some_and(|at|
            now.saturating_sub(at) < PRESSURE_SAMPLE_FRAMES)
        {
            return None;
        }
        self.pressure_at = Some(now);

        let Some(contact) = contact.filter(|contact| contact.hp > 0) else {
            self.pressure = None;
            return self.end_preparation(now, PreparationEndReason::NoSafePressure);
        };
        let previous = self.pressure.replace(PressureSample {
            target: contact.target,
            hp: contact.hp,
            points: contact.points,
            at: now,
        });
        let advantage = local_superiority(
            contact.screen,
            contact.points,
            contact.enemy_points,
            contact.ready_shooters,
        ) && !contact.serious_threat;

        if let Some(preparation) = self.preparation {
            let retained = previous.is_none_or(|old|
                i64::from(contact.points).saturating_mul(4)
                    >= i64::from(old.points).saturating_mul(3));
            if !advantage || preparation.target != contact.target || !retained {
                return self.end_preparation(now, PreparationEndReason::PressureLost);
            }
            if contact.coherent_guns >= preparation.guns_wanted {
                return self.end_preparation(now, PreparationEndReason::CohortReady);
            }
            return None;
        }

        let damaged_continuously = previous.is_some_and(|old|
            old.target == contact.target
                && old.hp > contact.hp
                && now.saturating_sub(old.at) <= PRESSURE_CONTINUITY_FRAMES
                && i64::from(contact.points).saturating_mul(4)
                    >= i64::from(old.points).saturating_mul(3));
        if !advantage
            || now < self.prepare_after
            || contact.coherent_guns >= 3
            || i64::from(contact.hp).saturating_mul(3) < i64::from(contact.strength)
            || !damaged_continuously
            || (!contact.legal_siege_available && contact.armed_guns < 3)
        {
            return None;
        }

        let preparation = Preparation {
            target: contact.target,
            front: contact.site,
            rally: contact.rally,
            guns_wanted: (contact.screen / 2).clamp(3, 5),
            began: now,
        };
        self.preparation = Some(preparation);
        Some(PreparationChange::Began(preparation))
    }

    fn record_sightings(&mut self, now: u64, reports: &[OpponentReport]) {
        for report in reports {
            let entry = self.sightings.entry(report.house).or_insert(OpponentSightings {
                last_seen: now,
                last_miner_seen: None,
                last_defense_seen: None,
            });
            entry.last_seen = now;
            if report.miner { entry.last_miner_seen = Some(now); }
            if report.operational_defense { entry.last_defense_seen = Some(now); }
        }
        self.sightings.retain(|_, intel|
            now.saturating_sub(intel.last_seen) < INTEL_LIFETIME);
    }

    pub fn observe(&mut self, now: u64, frame: CampaignFrame<'_>) -> Option<PhaseChange> {
        if frame.strategic_emergency
            || frame.raiders_visible > 0
            || frame.yards == 0
            || frame.refineries == 0
            || frame.harvesters == 0
        {
            let before = self.phase;
            self.phase = Phase::Contest;
            self.since = now;
            self.initialized = true;
            self.committed_points = 0;
            return (before != Phase::Contest).then_some(PhaseChange {
                before,
                after: Phase::Contest,
            });
        }
        if self.observed_at.is_some_and(|at|
            now.saturating_sub(at) < INTEL_SAMPLE_FRAMES)
        {
            return None;
        }
        self.observed_at = Some(now);
        self.record_sightings(now, frame.reports);

        let picture = Picture {
            has_known_opponent: self.sightings.values().any(|intel|
                now.saturating_sub(intel.last_seen) <= KNOWN_OPPONENT_FRAMES),
            economy_works: frame.yards > 0
                && frame.refineries > 0
                && frame.harvesters > 0,
            economy_surplus: frame.harvesters >= 2
                && (frame.income_per_minute.is_some_and(|income| income >= 1_200)
                    || frame.credits >= 7_000),
            emergency: frame.strategic_emergency || frame.raiders_visible > 0,
            attack_members: frame.fighter_cells.len(),
            coherent_members: coherent_members(frame.fighter_cells, frame.remembered_target),
            attack_points: frame.attack_points,
            live_batteries: frame.live_batteries,
            can_standoff: frame.can_standoff,
            advanced_available: frame.advanced_available,
        };
        self.update(now, picture)
    }

    pub fn update(&mut self, now: u64, picture: Picture) -> Option<PhaseChange> {
        self.wanted = commitment_size(picture);
        self.route = if picture.advanced_available && picture.economy_surplus {
            Route::Quality
        } else {
            Route::Mass
        };
        let current = self.phase;
        let elapsed = now.saturating_sub(self.since);
        let next = if !picture.economy_works
            || picture.emergency
            || !picture.has_known_opponent
        {
            Phase::Contest
        } else {
            match current {
                Phase::Contest if picture.attack_members >= MIN_COMMIT_FIGHTERS => Phase::Contain,
                Phase::Contest => Phase::Contest,
                Phase::Contain if elapsed >= CONTAIN_FRAMES => Phase::Stockpile,
                Phase::Contain => Phase::Contain,
                Phase::Stockpile if can_commit(picture, self.wanted, elapsed) => Phase::Commit,
                Phase::Stockpile => Phase::Stockpile,
                Phase::Commit if self.committed_points >= 2_500
                    && picture.attack_points.saturating_mul(2) < self.committed_points
                    => Phase::Refit,
                Phase::Commit => Phase::Commit,
                Phase::Refit if elapsed >= REFIT_FRAMES => Phase::Stockpile,
                Phase::Refit => Phase::Refit,
            }
        };
        if !self.initialized || next != current {
            self.initialized = true;
            self.phase = next;
            self.since = now;
            if next == Phase::Commit { self.committed_points = picture.attack_points; }
            if next == Phase::Contest { self.committed_points = 0; }
            if next != current {
                return Some(PhaseChange { before: current, after: next });
            }
        }
        None
    }
}
