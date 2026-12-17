//! Local security and stalled-front evidence migrated from Legacy
//! `assist/convergence.rs`. Only currently visible, host-projected contacts
//! participate; this module never manufactures a target or kill.

pub type Cell = (u16, u16);

pub const REVIEW_FRAMES: u64 = 1_080;
pub const RETRY_FRAMES: u64 = 1_200;
pub const REVIEW_RADIUS: i32 = 12;
pub const SAMPLE_GAP_LIMIT: u64 = 180;
pub const OBSERVATION_PERIOD: u64 = 90;

pub fn cell_distance(a: Cell, b: Cell) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalEnemyFacts {
    pub entity: u64,
    pub cell: Cell,
    pub is_building: bool,
    pub spawned: bool,
    pub engineer: bool,
    pub agent: bool,
    pub weapon_range_cells: i32,
    pub mind_control_reach: bool,
}

/// Passive miners and spawned auxiliaries do not create a local emergency.
pub fn mobile_threat(enemy: LocalEnemyFacts) -> bool {
    !enemy.is_building && !enemy.spawned
        && (enemy.engineer || enemy.agent || enemy.weapon_range_cells > 0
            || enemy.mind_control_reach)
}

#[derive(Clone, Copy, Debug)]
pub struct IncomeSites<'a> {
    pub refineries: &'a [Cell],
    pub harvesters: &'a [Cell],
    pub yards: &'a [Cell],
}

pub fn near_income(sites: IncomeSites<'_>, cell: Cell) -> bool {
    sites.refineries.iter().any(|site| cell_distance(*site, cell) <= 12)
        || sites.harvesters.iter().any(|site| cell_distance(*site, cell) <= 10)
}

/// Rank a local contact from one formation anchor. Asset threats may recall a
/// force within 24 cells; other contacts must be within 12 cells.
pub fn local_rank(
    sites: IncomeSites<'_>,
    anchor: Cell,
    enemy: LocalEnemyFacts,
) -> Option<(bool, i32, u64)> {
    let asset = near_income(sites, enemy.cell)
        || sites.yards.iter().any(|site| cell_distance(*site, enemy.cell) <= 14);
    let distance = cell_distance(anchor, enemy.cell);
    (distance <= if asset { 24 } else { 12 })
        .then_some((!asset, distance, enemy.entity))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontSample {
    pub lane: u64,
    pub target: u64,
    pub cell: Cell,
    pub since: u64,
    pub best_hp: i32,
    pub last: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrontReview {
    pub sample: Option<FrontSample>,
    pub deferred: Option<(u64, Cell, u64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrontReviewEvent {
    None,
    Sampling,
    Deferred { lane: u64, cell: Cell, until: u64 },
}

impl FrontReview {
    fn sample_progress(
        &mut self,
        now: u64,
        lane: u64,
        target: u64,
        cell: Cell,
        hp: i32,
    ) -> FrontReviewEvent {
        if self.sample.is_none_or(|sample| sample.target != target || sample.lane != lane
            || now.saturating_sub(sample.last) > SAMPLE_GAP_LIMIT)
        {
            self.sample = Some(FrontSample {
                lane, target, cell, since: now, best_hp: hp, last: now,
            });
            return FrontReviewEvent::Sampling;
        }
        let Some(sample) = &mut self.sample else { return FrontReviewEvent::None; };
        sample.last = now;
        let meaningful_damage = (sample.best_hp / 20).clamp(10, 50);
        if hp <= sample.best_hp.saturating_sub(meaningful_damage) {
            sample.best_hp = hp;
            sample.since = now;
        }
        if now.saturating_sub(sample.since) < REVIEW_FRAMES {
            return FrontReviewEvent::Sampling;
        }
        let until = now.saturating_add(RETRY_FRAMES);
        self.deferred = Some((lane, sample.cell, until));
        let deferred_cell = sample.cell;
        self.sample = None;
        FrontReviewEvent::Deferred { lane, cell: deferred_cell, until }
    }

    pub fn pause(&mut self) { self.sample = None; }

    pub fn defer_failed_charge(&mut self, now: u64, lane: u64, cell: Cell) {
        self.sample = None;
        self.deferred = Some((lane, cell, now.saturating_add(RETRY_FRAMES)));
    }

    /// Observe one front at the 90-frame cadence. Visibility and building type
    /// must be established before the host supplies health.
    pub fn observe(
        &mut self,
        now: u64,
        lane: u64,
        target: u64,
        cell: Cell,
        visible_building_hp: Option<i32>,
    ) -> FrontReviewEvent {
        if self.sample.is_some_and(|sample| sample.target != target || sample.lane != lane) {
            self.pause();
        }
        if now % OBSERVATION_PERIOD != 0 { return FrontReviewEvent::None; }
        let Some(hp) = visible_building_hp.filter(|_| target != 0) else {
            self.pause();
            return FrontReviewEvent::None;
        };
        self.sample_progress(now, lane, target, cell, hp)
    }

    pub fn deferred(&self, now: u64) -> Option<(u64, Cell)> {
        self.deferred.filter(|(_, _, until)| now < *until)
            .map(|(lane, cell, _)| (lane, cell))
    }
}

/// Deprioritize the blocked gun line while retaining an all-candidate fallback.
pub fn outside_deferred(
    enemy: LocalEnemyFacts,
    deferred: Option<(u64, Cell)>,
) -> bool {
    deferred.is_none_or(|(id, cell)| enemy.entity != id
        && cell_distance(enemy.cell, cell) > REVIEW_RADIUS)
}
