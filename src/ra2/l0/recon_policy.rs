//! Shared observation objectives and travel-lease policy migrated from Legacy
//! `assist/recon.rs`. Remembered identities produce coordinate observation
//! work only; they never authorize a click on a hidden entity.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

pub type Cell = (u16, u16);

pub const SAMPLE_FRAMES: u64 = 90;
pub const ASSIGN_FRAMES: u64 = 120;
pub const PROGRESS_FRAMES: u64 = 900;
pub const REVISIT_AGE: u64 = 180;
pub const REVISIT_COOLDOWN: u64 = 450;
pub const COVERAGE_AGE: u64 = 1_800;
pub const MOBILE_REPORT_AGE: u64 = COVERAGE_AGE * 3;
pub const ASSIGN_WORK: usize = 4;
pub const FAILED_CELL_COOLDOWN: u64 = 900;
pub const DUPLICATE_RADIUS: i32 = 18;

fn cell_distance(a: Cell, b: Cell) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interest {
    Power,
    Yard,
    Factory,
    Logistics,
    Technology,
    Other,
    Mobile,
}

impl Interest {
    pub const fn priority(self) -> i32 {
        match self {
            Self::Power | Self::Yard => 5,
            Self::Factory => 4,
            Self::Logistics | Self::Technology => 3,
            Self::Mobile => 2,
            Self::Other => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InterestFacts {
    pub building: bool,
    pub build_const_eligible: bool,
    pub weapons_factory: bool,
    pub factory: bool,
    pub positive_power: bool,
    pub resource_destination: bool,
    pub capturable: bool,
    pub infantry_or_vehicle: bool,
    pub spawned: bool,
    pub combat_unit: bool,
}

pub const fn interest(facts: InterestFacts) -> Option<Interest> {
    if facts.building {
        if facts.build_const_eligible { Some(Interest::Yard) }
        else if facts.weapons_factory || facts.factory { Some(Interest::Factory) }
        else if facts.positive_power { Some(Interest::Power) }
        else if facts.resource_destination { Some(Interest::Logistics) }
        else if facts.capturable { Some(Interest::Technology) }
        else { Some(Interest::Other) }
    } else if facts.infantry_or_vehicle && !facts.spawned && facts.combat_unit {
        Some(Interest::Mobile)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site {
    pub cell: Cell,
    pub interest: Interest,
    pub hostile: bool,
    pub last_seen: u64,
    pub last_probed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Frontier,
    Revisit(u64),
    MapAsset(Cell),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assignment {
    pub destination: Cell,
    pub purpose: Purpose,
    pub best_distance: i32,
    pub last_progress: u64,
    pub began: u64,
    pub borrowed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub destination: Cell,
    pub purpose: Purpose,
    pub utility: i32,
}

pub fn separated(cell: Cell, occupied: &BTreeSet<Cell>) -> bool {
    occupied.iter().all(|other| cell_distance(cell, *other) >= DUPLICATE_RADIUS)
}

pub fn better(candidate: Candidate, current: Option<Candidate>) -> Option<Candidate> {
    match current {
        Some(old) if (old.utility, Reverse(old.destination))
            >= (candidate.utility, Reverse(candidate.destination)) => Some(old),
        _ => Some(candidate),
    }
}

pub fn dangerous(cell: Cell, threats: &[(Cell, i32)]) -> bool {
    threats.iter().any(|(at, radius)| cell_distance(cell, *at) <= *radius)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconMovement {
    GroundBound,
    NativeZone,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaypointFacts {
    pub in_playfield: bool,
    pub has_ground_grid: bool,
    pub ground_walkable: bool,
    pub reachable: bool,
    pub safe_leg: bool,
}

pub fn eligible_waypoint(
    now: u64,
    cell: Cell,
    movement: ReconMovement,
    facts: WaypointFacts,
    threats: &[(Cell, i32)],
    blocked: &BTreeMap<Cell, u64>,
    occupied: &BTreeSet<Cell>,
) -> bool {
    facts.in_playfield
        && (movement == ReconMovement::NativeZone || !facts.has_ground_grid
            || facts.ground_walkable)
        && facts.reachable && facts.safe_leg && !dangerous(cell, threats)
        && blocked.get(&cell).is_none_or(|until| now >= *until)
        && separated(cell, occupied)
}

pub fn sector_representative(
    x: u16,
    y: u16,
    width: u16,
    height: u16,
    mut playable: impl FnMut(u16, u16) -> bool,
) -> Option<Cell> {
    (y..y.saturating_add(4).min(height)).flat_map(|yy|
        (x..x.saturating_add(4).min(width)).map(move |xx| (xx, yy)))
        .filter(|(xx, yy)| playable(*xx, *yy))
        .min_by_key(|cell| (cell_distance(*cell,
            (x.saturating_add(1), y.saturating_add(1))), *cell))
}

pub const fn keep_site(owned: bool, visible: bool, present: bool) -> bool {
    !owned && (!visible || present)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PurposeVisibility {
    pub destination_visible: bool,
    pub map_asset_visible: bool,
    /// None means the remembered site has already been removed.
    pub revisit_site_visible: Option<bool>,
}

pub const fn observation_complete(purpose: Purpose, visibility: PurposeVisibility) -> bool {
    match purpose {
        Purpose::Frontier => visibility.destination_visible,
        Purpose::MapAsset(_) => visibility.map_asset_visible,
        Purpose::Revisit(_) => match visibility.revisit_site_visible {
            Some(visible) => visible,
            None => true,
        },
    }
}

pub fn spare_search_slots(idle: usize, active: usize, fighting: bool) -> usize {
    let share = if fighting { 10 } else { 6 };
    idle.saturating_add(active).div_ceil(share).saturating_sub(active)
}

pub fn record_progress(assignment: &mut Assignment, now: u64, cell: Cell) {
    let distance = cell_distance(cell, assignment.destination);
    if distance < assignment.best_distance {
        assignment.best_distance = distance;
        assignment.last_progress = now;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibleSite {
    pub entity: u64,
    pub cell: Cell,
    pub interest: Interest,
    pub hostile: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiteResolution {
    pub entity: u64,
    pub owned: bool,
    pub cell_visible: bool,
    pub present: bool,
    /// An expired mobile report survives only while a real observation owner
    /// still needs or is currently performing its verification.
    pub keep_expired_mobile: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissionReviewFacts {
    pub actor: u64,
    pub cell: Option<Cell>,
    pub controllable: bool,
    pub in_service: bool,
    pub health_permille: u16,
    pub deployed: bool,
    pub seen: bool,
    pub contact: bool,
    pub unsafe_leg: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissionEnd {
    pub actor: u64,
    pub destination: Cell,
    pub purpose: Purpose,
    pub failed: bool,
    pub seen: bool,
    pub contact: bool,
    pub stalled: bool,
    pub arrived: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Director {
    sites: BTreeMap<u64, Site>,
    missions: BTreeMap<u64, Assignment>,
    blocked: BTreeMap<Cell, u64>,
    observed_at: Option<u64>,
    pub next_assign: u64,
    priority_asset: Option<Cell>,
    sector_seen: BTreeMap<Cell, u64>,
    sector_cells: Vec<Cell>,
    sector_sample: Option<u64>,
    retired: BTreeMap<u64, Cell>,
    cursor: usize,
}

impl Director {
    pub fn prioritize_asset(&mut self, cell: Option<Cell>) { self.priority_asset = cell; }

    pub fn destination(&self, actor: u64) -> Option<Cell> {
        self.missions.get(&actor).map(|mission| mission.destination)
    }

    pub fn sweeping(&self, actor: u64) -> bool { self.missions.contains_key(&actor) }

    pub fn actors(&self) -> impl Iterator<Item = u64> + '_ {
        self.missions.keys().copied()
    }

    pub fn sites(&self) -> &BTreeMap<u64, Site> { &self.sites }

    pub fn missions(&self) -> &BTreeMap<u64, Assignment> { &self.missions }

    pub fn blocked(&self) -> &BTreeMap<Cell, u64> { &self.blocked }

    pub fn retired(&self) -> &BTreeMap<u64, Cell> { &self.retired }

    /// Production-only or forces-disabled sessions release travel ownership
    /// without erasing remembered observation sites.
    pub fn disable_missions(&mut self, now: u64) -> Vec<u64> {
        let actors: Vec<_> = self.missions.keys().copied().collect();
        for actor in &actors { self.release(*actor, false, now); }
        self.retired.clear();
        actors
    }

    pub fn hidden_hostile_site(&self, entity: u64, visible: bool) -> Option<(Cell, u64)> {
        let site = self.sites.get(&entity)?;
        (site.hostile && !visible).then_some((site.cell, site.last_seen))
    }

    pub fn enemy_search_site(
        &self,
        anchor: Cell,
        visible_cells: &BTreeSet<Cell>,
    ) -> Option<Cell> {
        self.sites.values().filter(|site| site.hostile
            && !visible_cells.contains(&site.cell))
            .min_by_key(|site| (cell_distance(anchor, site.cell)
                - site.interest.priority() * 2, site.last_probed, site.cell))
            .map(|site| site.cell)
    }

    pub fn survey_due(&self, now: u64) -> bool {
        self.observed_at.is_none_or(|at| now.saturating_sub(at) >= SAMPLE_FRAMES)
    }

    /// Visible reports update every frame. A periodic resolution pass removes
    /// only positively disproved or owned sites; darkness is not destruction.
    pub fn observe_sites(
        &mut self,
        now: u64,
        visible: &[VisibleSite],
        resolutions: Option<&[SiteResolution]>,
    ) {
        for report in visible {
            let last_probed = self.sites.get(&report.entity).map_or(0, |site| site.last_probed);
            self.sites.insert(report.entity, Site {
                cell: report.cell,
                interest: report.interest,
                hostile: report.hostile,
                last_seen: now,
                last_probed,
            });
        }
        let Some(resolutions) = resolutions else { return; };
        self.observed_at = Some(now);
        self.sites.retain(|entity, site| {
            let Some(row) = resolutions.iter().find(|row| row.entity == *entity) else {
                return true;
            };
            keep_site(row.owned, row.cell_visible, row.present)
                && (site.interest != Interest::Mobile
                    || now.saturating_sub(site.last_seen) < MOBILE_REPORT_AGE
                    || row.keep_expired_mobile)
        });
        self.blocked.retain(|_, until| now < *until);
    }

    pub fn ensure_sector_cells(
        &mut self,
        width: u16,
        height: u16,
        mut playable: impl FnMut(u16, u16) -> bool,
    ) {
        if !self.sector_cells.is_empty() { return; }
        for y in (0..height).step_by(4) {
            for x in (0..width).step_by(4) {
                if let Some(cell) = sector_representative(x, y, width, height,
                    |xx, yy| playable(xx, yy))
                {
                    self.sector_cells.push(cell);
                }
            }
        }
    }

    pub fn sample_sectors(
        &mut self,
        now: u64,
        mut visible: impl FnMut(Cell) -> bool,
    ) -> bool {
        if self.sector_sample.is_some_and(|at| now.saturating_sub(at) < 120) {
            return false;
        }
        self.sector_sample = Some(now);
        for &cell in &self.sector_cells {
            if visible(cell) { self.sector_seen.insert(cell, now); }
        }
        true
    }

    fn purpose_cell(&self, assignment: Assignment) -> Cell {
        match assignment.purpose {
            Purpose::Revisit(entity) => self.sites.get(&entity)
                .map_or(assignment.destination, |site| site.cell),
            Purpose::MapAsset(cell) => cell,
            Purpose::Frontier => assignment.destination,
        }
    }

    fn release(&mut self, actor: u64, failed: bool, now: u64) -> Option<Assignment> {
        let assignment = self.missions.remove(&actor)?;
        if failed {
            self.blocked.insert(assignment.destination,
                now.saturating_add(FAILED_CELL_COOLDOWN));
            self.retired.insert(actor, assignment.destination);
        }
        if let Purpose::Revisit(entity) = assignment.purpose {
            if let Some(site) = self.sites.get_mut(&entity) { site.last_probed = now; }
        }
        Some(assignment)
    }

    /// Specialist ownership wins over a reconnaissance lease.
    pub fn reconcile_owners(
        &mut self,
        unavailable: &BTreeSet<u64>,
        detached: &BTreeSet<u64>,
        now: u64,
    ) -> Vec<u64> {
        let conflicts: Vec<_> = self.actors()
            .filter(|actor| unavailable.contains(actor) || detached.contains(actor))
            .collect();
        for actor in &conflicts {
            self.release(*actor, false, now);
            self.retired.remove(actor);
        }
        conflicts
    }

    pub fn review_missions(
        &mut self,
        now: u64,
        reviews: &[MissionReviewFacts],
    ) -> Vec<MissionEnd> {
        let mut ended = Vec::new();
        for review in reviews {
            let Some(mut assignment) = self.missions.get(&review.actor).copied() else {
                continue;
            };
            let valid = review.controllable && !review.in_service
                && review.health_permille >= 550 && !review.deployed;
            if let Some(cell) = review.cell { record_progress(&mut assignment, now, cell); }
            let stalled = now.saturating_sub(assignment.last_progress) >= PROGRESS_FRAMES;
            let arrived = review.cell.is_some_and(|cell|
                cell_distance(cell, assignment.destination) <= 1);
            if review.seen || !valid || review.contact || stalled || arrived || review.unsafe_leg {
                let failed = valid && !review.seen
                    && (stalled || arrived || review.unsafe_leg || review.contact);
                self.release(review.actor, failed, now);
                ended.push(MissionEnd {
                    actor: review.actor,
                    destination: assignment.destination,
                    purpose: assignment.purpose,
                    failed,
                    seen: review.seen,
                    contact: review.contact,
                    stalled,
                    arrived,
                });
            } else {
                self.missions.insert(review.actor, assignment);
            }
        }
        ended
    }

    /// Select the best safe observation post around remembered sites. The
    /// caller supplies current visibility and native route/safety proof.
    pub fn revisit_candidate(
        &self,
        now: u64,
        from: Cell,
        preferred: Option<u64>,
        occupied: &BTreeSet<Cell>,
        urgent_sites: &BTreeSet<u64>,
        mut visible: impl FnMut(Cell) -> bool,
        mut safe: impl FnMut(Cell) -> bool,
    ) -> Option<Candidate> {
        let mut sites: Vec<_> = self.sites.iter().filter(|(entity, site)|
            preferred.is_none_or(|want| want == **entity)
                && !visible(site.cell) && separated(site.cell, occupied)
                && (preferred.is_some() || now.saturating_sub(site.last_seen) >= REVISIT_AGE)
                && (site.last_probed == 0
                    || now.saturating_sub(site.last_probed) >= REVISIT_COOLDOWN)
                && !self.missions.values().any(|mission|
                    mission.purpose == Purpose::Revisit(**entity)))
            .map(|(&entity, &site)| {
                let urgent = self.priority_asset == Some(site.cell)
                    || urgent_sites.contains(&entity);
                let age = now.saturating_sub(site.last_seen.max(site.last_probed)) / 120;
                let score = 800 + site.interest.priority() * 60
                    + i32::try_from(age.min(100_000)).unwrap_or(100_000) * 12
                    + if urgent { 1_600 } else { 0 };
                (Reverse(score - cell_distance(from, site.cell) * 2), entity, site)
            }).collect();
        sites.sort_by_key(|(score, entity, _)| (*score, *entity));
        let head = sites.len().min(12);
        let tail = &sites[head..];
        let offset = ((now / ASSIGN_FRAMES) as usize).wrapping_mul(8)
            % tail.len().max(1);
        let rows: Vec<_> = sites[..head].iter().chain(tail.iter().cycle()
            .skip(offset).take(tail.len().min(8))).copied().collect();
        let mut best = None;
        for (score, entity, site) in rows {
            for radius in [3i32, 5, 8, 12, 16] {
                for (dx, dy) in [(radius, 0), (-radius, 0), (0, radius), (0, -radius),
                    (radius, radius), (-radius, radius), (radius, -radius), (-radius, -radius)]
                {
                    let (Ok(x), Ok(y)) = (
                        u16::try_from(i32::from(site.cell.0) + dx),
                        u16::try_from(i32::from(site.cell.1) + dy),
                    ) else { continue; };
                    let destination = (x, y);
                    if cell_distance(from, destination) <= 1 { continue; }
                    let candidate = Candidate {
                        destination,
                        purpose: Purpose::Revisit(entity),
                        utility: score.0 - radius * 20 - cell_distance(from, destination),
                    };
                    if better(candidate, best) == best { continue; }
                    if separated(destination, occupied) && safe(destination) {
                        best = Some(candidate);
                    }
                }
            }
        }
        best
    }

    pub fn map_asset_candidate(
        &self,
        from: Cell,
        asset: Cell,
        utility: i32,
        occupied: &BTreeSet<Cell>,
        mut safe: impl FnMut(Cell) -> bool,
    ) -> Option<Candidate> {
        if !separated(asset, occupied) { return None; }
        let mut best = None;
        for radius in [3i32, 5, 8, 12] {
            for (dx, dy) in [(radius, 0), (-radius, 0), (0, radius), (0, -radius),
                (radius, radius), (-radius, radius), (radius, -radius), (-radius, -radius)]
            {
                let (Ok(x), Ok(y)) = (
                    u16::try_from(i32::from(asset.0) + dx),
                    u16::try_from(i32::from(asset.1) + dy),
                ) else { continue; };
                let destination = (x, y);
                if cell_distance(from, destination) > 1
                    && separated(destination, occupied) && safe(destination)
                {
                    best = better(Candidate {
                        destination,
                        purpose: Purpose::MapAsset(asset),
                        utility: utility - radius * 20 - cell_distance(from, destination) * 2,
                    }, best);
                }
            }
        }
        best
    }

    pub fn frontier_candidate(
        &self,
        now: u64,
        from: Cell,
        occupied: &BTreeSet<Cell>,
        mut visible: impl FnMut(Cell) -> bool,
        mut revealed: impl FnMut(Cell) -> bool,
        mut in_playfield: impl FnMut(Cell) -> bool,
        mut safe: impl FnMut(Cell) -> bool,
    ) -> Option<Candidate> {
        let mut rank = None;
        let mut best = None;
        for &cell in &self.sector_cells {
            if visible(cell) || cell_distance(from, cell) < 3 || !in_playfield(cell)
                || !separated(cell, occupied)
            {
                continue;
            }
            let last = self.sector_seen.get(&cell).copied();
            if last.is_some_and(|at| now.saturating_sub(at) < COVERAGE_AGE) { continue; }
            let unexplored = !revealed(cell);
            let score = (unexplored, last.is_none(),
                Reverse(last.unwrap_or(0) / COVERAGE_AGE),
                Reverse(cell_distance(from, cell)), Reverse(cell));
            if rank.is_some_and(|old| old >= score) || !safe(cell) { continue; }
            rank = Some(score);
            let age = now.saturating_sub(last.unwrap_or(0)) / 120;
            let utility = (if unexplored { 1_800 } else { 500 })
                + i32::try_from(age.min(100_000)).unwrap_or(100_000) * 12
                - cell_distance(from, cell) * 2;
            best = Some(Candidate { destination: cell, purpose: Purpose::Frontier, utility });
        }
        best
    }

    pub fn select_assignments(
        &mut self,
        now: u64,
        live_front: bool,
        options: &[DispatchOption],
    ) -> Vec<DispatchChoice> {
        if now % 30 != 0 || now < self.next_assign { return Vec::new(); }
        self.next_assign = now.saturating_add(ASSIGN_FRAMES);
        let mut rows: Vec<_> = options.iter().copied()
            .filter(|option| option.unit.eligible())
            .collect();
        let active_borrowed = self.missions.values().filter(|mission| mission.borrowed).count();
        let idle = rows.iter().filter(|option| !option.unit.scout).count();
        let mut spare = spare_search_slots(idle, active_borrowed, live_front);
        rows.sort_by_key(|option| (!option.unit.scout,
            option.unit.wanted_target.is_none(), Reverse(option.unit.speed), option.unit.actor));
        let head = rows.len().min(4);
        let tail_len = rows.len().saturating_sub(head);
        if tail_len > 0 {
            let shift = self.cursor % tail_len;
            rows[head..].rotate_left(shift);
            self.cursor = self.cursor.wrapping_add(4);
        }
        let mut occupied: BTreeSet<_> = self.missions.values()
            .flat_map(|mission| [self.purpose_cell(*mission), mission.destination])
            .collect();
        let mut selected = Vec::new();
        for option in rows.into_iter().take(12) {
            if selected.len() >= ASSIGN_WORK { break; }
            if !option.unit.scout && option.unit.wanted_target.is_none() && spare == 0 {
                continue;
            }
            let Some(candidate) = option.candidate else { continue; };
            let purpose_cell = match candidate.purpose {
                Purpose::Revisit(entity) => self.sites.get(&entity)
                    .map_or(candidate.destination, |site| site.cell),
                Purpose::MapAsset(cell) => cell,
                Purpose::Frontier => candidate.destination,
            };
            if !separated(candidate.destination, &occupied)
                || !separated(purpose_cell, &occupied)
            {
                continue;
            }
            let assignment = Assignment {
                destination: candidate.destination,
                purpose: candidate.purpose,
                best_distance: cell_distance(option.unit.cell, candidate.destination),
                last_progress: now,
                began: now,
                borrowed: !option.unit.scout,
            };
            self.missions.insert(option.unit.actor, assignment);
            self.retired.remove(&option.unit.actor);
            occupied.insert(candidate.destination);
            occupied.insert(purpose_cell);
            if assignment.borrowed { spare = spare.saturating_sub(1); }
            selected.push(DispatchChoice { actor: option.unit.actor, assignment });
        }
        selected
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconSlot {
    Infantry,
    Vehicle,
    Ship,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReconUnitFacts {
    pub actor: u64,
    pub cell: Cell,
    pub scout: bool,
    pub wanted_target: Option<u64>,
    pub speed: i32,
    pub available: bool,
    pub health_permille: u16,
    pub irreplaceable: bool,
    pub harvester: bool,
    pub yard_maker: bool,
    pub carries: bool,
    pub elite: bool,
    pub sweeping: bool,
    pub fixed_wing: bool,
    pub slot: ReconSlot,
    pub under_attack: bool,
    pub search_ready: bool,
    pub live_front: bool,
    pub defender: bool,
    pub tracked_task: bool,
    pub tracked_hold: bool,
    pub factory_handoff: bool,
    pub joint_reserved: bool,
    pub siege_member: bool,
    pub deployed: bool,
    pub ordered_this_frame: bool,
    pub fighting: bool,
    pub destination_object: bool,
    pub native_destination: Option<Cell>,
    pub retired_destination: Option<Cell>,
    pub nearby_contact: bool,
    pub owner_ready: bool,
}

impl ReconUnitFacts {
    pub fn eligible(self) -> bool {
        self.available && self.health_permille >= 700 && !self.irreplaceable
            && !self.harvester && !self.yard_maker && !self.carries && !self.elite
            && !self.sweeping && !self.fixed_wing
            && (self.scout || matches!(self.slot,
                ReconSlot::Infantry | ReconSlot::Vehicle | ReconSlot::Ship))
            && (self.scout || !self.under_attack
                && (self.wanted_target.is_some() || self.search_ready)
                && (!self.live_front || !self.defender))
            && !self.tracked_task && !self.tracked_hold && !self.factory_handoff
            && !self.joint_reserved && !self.siege_member && !self.deployed
            && !self.ordered_this_frame && !self.fighting
            && (!self.destination_object || self.wanted_target.is_some())
            && (self.native_destination.is_none() || self.wanted_target.is_some()
                || self.retired_destination.is_some_and(|retired|
                    self.native_destination == Some(retired)))
            && !self.nearby_contact && self.owner_ready
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DispatchOption {
    pub unit: ReconUnitFacts,
    pub candidate: Option<Candidate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DispatchChoice {
    pub actor: u64,
    pub assignment: Assignment,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RetiredStopFacts {
    pub available: bool,
    pub ordered_this_frame: bool,
    pub sweeping: bool,
    pub tracker_primary_goal: bool,
    pub native_destination_matches: bool,
    pub fighting: bool,
    pub tracked_task: bool,
}

pub const fn should_stop_retired(facts: RetiredStopFacts) -> bool {
    facts.available && !facts.ordered_this_frame && !facts.sweeping
        && !facts.tracker_primary_goal && facts.native_destination_matches
        && !facts.fighting && !facts.tracked_task
}
