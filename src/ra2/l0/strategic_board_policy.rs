//! Low-frequency strategic reading migrated from Legacy
//! `assist/strategic_board.rs`. Region labels, core alarms, stall evidence, and
//! supplemental shore targets are proposals, never movement permission.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

pub type Cell = (u16, u16);

pub const CORE_REVIEW_FRAMES: u64 = 30;
pub const BOARD_REVIEW_FRAMES: u64 = 300;
pub const STALL_FRAMES: u64 = 900;
pub const MAX_CORE_CONTACTS: usize = 32;
pub const MAX_ROUTE_ACTORS: usize = 8;
pub const MAX_ROUTE_TARGETS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKnowledge {
    Unknown,
    Explored,
    Visible,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegionChannels {
    pub own_asset: u32,
    pub control: u32,
    pub unresolved: u32,
    pub ground: u32,
    pub air: u32,
    pub hostile_asset: u32,
    pub friendly: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(usize)]
pub enum RegionPolicy {
    Hold,
    Take,
    Contest,
    Contain,
    Bypass,
    Raid,
    Scout,
}

pub fn region_policy(
    channels: RegionChannels,
    knowledge: TileKnowledge,
    ore: u32,
) -> RegionPolicy {
    if channels.own_asset > 0 { return RegionPolicy::Hold; }
    if knowledge == TileKnowledge::Unknown { return RegionPolicy::Scout; }
    if channels.control > 0 || channels.unresolved > 0 { return RegionPolicy::Contain; }
    let pressure = channels.ground.saturating_add(channels.air);
    if channels.hostile_asset > 0 {
        if pressure > 0 && (channels.friendly == 0 || pressure > channels.friendly) {
            RegionPolicy::Contain
        } else if channels.friendly > 0 {
            RegionPolicy::Contest
        } else {
            RegionPolicy::Raid
        }
    } else if pressure > 0 {
        if channels.friendly > 0 { RegionPolicy::Contest } else { RegionPolicy::Contain }
    } else if ore > 0 {
        RegionPolicy::Take
    } else {
        RegionPolicy::Bypass
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub policy: RegionPolicy,
    pub ore: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionTile {
    pub cell: Cell,
    pub channels: RegionChannels,
    pub knowledge: TileKnowledge,
    pub ore: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionSummary {
    pub counts: [usize; 7],
    pub regions: BTreeMap<Cell, Region>,
}

pub fn classify_regions(tiles: &[RegionTile]) -> RegionSummary {
    let mut counts = [0usize; 7];
    let mut regions = BTreeMap::new();
    for tile in tiles {
        let policy = region_policy(tile.channels, tile.knowledge, tile.ore);
        counts[policy as usize] = counts[policy as usize].saturating_add(1);
        regions.insert(tile.cell, Region { policy, ore: tile.ore });
    }
    RegionSummary { counts, regions }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stall {
    since: Option<u64>,
    last: Option<u64>,
}

impl Stall {
    pub fn sample(&mut self, now: u64, waiting: bool) -> bool {
        if !waiting {
            self.since = None;
            self.last = None;
            return false;
        }
        if self.last.is_none_or(|last|
            now < last || now.saturating_sub(last) > BOARD_REVIEW_FRAMES)
        {
            self.since = Some(now);
        }
        self.last = Some(now);
        now.saturating_sub(*self.since.get_or_insert(now)) >= STALL_FRAMES
    }
}

pub fn waiting_for_front(available: usize, idle: usize, live_front: bool) -> bool {
    !live_front && available >= 6 && idle >= 6 && idle >= available.div_ceil(2)
}

pub fn sole(rows: &[u64]) -> Option<u64> {
    if let [id] = rows { Some(*id) } else { None }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoreAssets {
    pub yards: Vec<u64>,
    pub refineries: Vec<u64>,
    pub ground_factories: Vec<u64>,
}

impl CoreAssets {
    pub fn sole_assets(&self) -> BTreeSet<u64> {
        [sole(&self.yards), sole(&self.refineries), sole(&self.ground_factories)]
            .into_iter().flatten().collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreContactFacts {
    pub attacker: u64,
    pub target: u64,
    pub distance: i32,
    pub reach: i32,
    pub ready: bool,
    pub intelligence_contact: bool,
    pub target_owned: bool,
    pub target_observed: bool,
    pub attacker_targets_target: bool,
    pub attacker_operational: bool,
    pub can_hurt: bool,
    pub engage_possible: bool,
}

impl CoreContactFacts {
    fn relation_current(self) -> bool {
        self.intelligence_contact && self.target_owned && self.target_observed
            && self.attacker_targets_target
    }
}

pub const fn core_pressure(distance: i32, reach: i32, ready: bool) -> bool {
    ready || reach > 0 && distance <= reach.saturating_add(2)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoreWatch {
    sampled_at: Option<u64>,
    contacts: BTreeMap<u64, u64>,
}

impl CoreWatch {
    pub fn at_risk(&self) -> bool { !self.contacts.is_empty() }

    pub fn contacts(&self) -> &BTreeMap<u64, u64> { &self.contacts }

    pub fn targeted(&self, actor: u64) -> bool {
        self.contacts.values().any(|target| *target == actor)
    }

    /// Retain only current relationships every call, then rebuild the bounded
    /// pressure sample every 30 frames.
    pub fn refresh(
        &mut self,
        now: u64,
        assets: &CoreAssets,
        sightings: &[CoreContactFacts],
    ) -> bool {
        self.contacts.retain(|attacker, target| sightings.iter().any(|row|
            row.attacker == *attacker && row.target == *target && row.relation_current()));
        if self.sampled_at.is_some_and(|at|
            now >= at && now.saturating_sub(at) < CORE_REVIEW_FRAMES)
        {
            return false;
        }
        self.sampled_at = Some(now);
        self.contacts.clear();
        let core = assets.sole_assets();
        if core.is_empty() { return true; }
        let mut rows: Vec<_> = sightings.iter().copied()
            .filter(|row| core.contains(&row.target) && row.relation_current())
            .collect();
        rows.sort_by_key(|row| (row.distance, row.attacker, row.target));
        for row in rows.into_iter().take(MAX_CORE_CONTACTS) {
            if row.attacker_operational && row.can_hurt && row.engage_possible
                && core_pressure(row.distance, row.reach, row.ready)
            {
                self.contacts.insert(row.attacker, row.target);
            }
        }
        true
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaitFacts {
    pub forces_enabled: bool,
    pub core_at_risk: bool,
    pub under_attack: bool,
    pub mobilizing: bool,
    pub blackout: bool,
    pub has_zone_grid: bool,
    pub field_truncated: bool,
    pub available: usize,
    pub idle: usize,
    pub live_front: bool,
}

impl WaitFacts {
    pub fn waiting(self) -> bool {
        self.forces_enabled && !self.core_at_risk && !self.under_attack
            && !self.mobilizing && !self.blackout && self.has_zone_grid
            && !self.field_truncated
            && waiting_for_front(self.available, self.idle, self.live_front)
    }
}

fn region_rank(region: Option<Region>) -> (u8, Reverse<u32>) {
    let priority = match region.map(|region| region.policy) {
        Some(RegionPolicy::Raid) => 0,
        Some(RegionPolicy::Contest) => 1,
        Some(RegionPolicy::Contain) => 2,
        _ => 3,
    };
    (priority, Reverse(region.map_or(0, |region| region.ore)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShoreCandidate {
    pub entity: u64,
    pub cell: Cell,
    pub capital: bool,
    pub region: Option<Region>,
    pub distance_from_home: i32,
    pub intelligence_contact: bool,
    pub invulnerable: bool,
    pub building: bool,
    pub capture_prize: bool,
    pub ground_witness: bool,
    pub shore_possible: bool,
}

pub fn select_shore(now: u64, candidates: &[ShoreCandidate]) -> Option<ShoreCandidate> {
    let mut rows: Vec<_> = candidates.iter().copied()
        .filter(|row| row.intelligence_contact && !row.invulnerable
            && row.building && !row.capture_prize)
        .collect();
    rows.sort_by_key(|row| (!row.capital, region_rank(row.region),
        row.distance_from_home, row.entity));
    if !rows.is_empty() {
        let shift = ((now / BOARD_REVIEW_FRAMES) as usize)
            .wrapping_mul(MAX_ROUTE_TARGETS) % rows.len();
        rows.rotate_left(shift);
    }
    rows.into_iter().take(MAX_ROUTE_TARGETS)
        .find(|row| !row.ground_witness && row.shore_possible)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StrategicBoard {
    pub field_at: Option<u64>,
    pub regions: BTreeMap<Cell, Region>,
    pub stall: Stall,
    pub shore: Option<ShoreCandidate>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoardReview {
    pub reviewed: bool,
    pub counts: [usize; 7],
    pub stalled: bool,
    pub shore: Option<ShoreCandidate>,
}

impl StrategicBoard {
    pub fn review(
        &mut self,
        now: u64,
        field_available: bool,
        tiles: &[RegionTile],
        wait: WaitFacts,
        shore_candidates: &[ShoreCandidate],
    ) -> BoardReview {
        if self.field_at.is_some_and(|at|
            now >= at && now.saturating_sub(at) < BOARD_REVIEW_FRAMES)
        {
            return BoardReview { shore: self.shore, ..BoardReview::default() };
        }
        self.field_at = Some(now);
        self.shore = None;
        if !field_available {
            self.regions.clear();
            self.stall.sample(now, false);
            return BoardReview { reviewed: true, ..BoardReview::default() };
        }
        let summary = classify_regions(tiles);
        self.regions = summary.regions;
        let stalled = self.stall.sample(now, wait.waiting());
        if stalled { self.shore = select_shore(now, shore_candidates); }
        BoardReview {
            reviewed: true,
            counts: summary.counts,
            stalled,
            shore: self.shore,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShoreRevalidationFacts {
    pub forces_enabled: bool,
    pub core_at_risk: bool,
    pub under_attack: bool,
    pub mobilizing: bool,
    pub blackout: bool,
    pub live_front: bool,
    pub intelligence_contact: bool,
    pub cell_unchanged: bool,
    pub type_still_building: bool,
    pub invulnerable: bool,
    pub capture_prize: bool,
}

pub fn shore_target_valid(
    now: u64,
    field_at: Option<u64>,
    facts: ShoreRevalidationFacts,
) -> bool {
    field_at.is_some_and(|at| now >= at && now.saturating_sub(at) < BOARD_REVIEW_FRAMES)
        && facts.forces_enabled && !facts.core_at_risk && !facts.under_attack
        && !facts.mobilizing && !facts.blackout && !facts.live_front
        && facts.intelligence_contact && facts.cell_unchanged && facts.type_still_building
        && !facts.invulnerable && !facts.capture_prize
}
