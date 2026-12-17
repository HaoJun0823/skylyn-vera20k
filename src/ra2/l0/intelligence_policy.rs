//! Opt-in intelligence shadow migrated from Legacy `assist/intelligence.rs`.
//! It samples already-finalized proposals and current legal contacts. Nothing
//! in this module grants command, visibility, targeting, or path authority.

use std::collections::BTreeSet;

pub type Cell = (u16, u16);
pub type ActorId = u64;

pub const SAMPLE_TICKS: u64 = 150;
pub const FIELD_TICKS: u64 = 300;
pub const MAX_SOURCES: usize = 2_048;
pub const MAX_SLOTS: usize = 64;
pub const MAX_PAIRS: usize = 32;
pub const MAX_BUILD_QUOTES: usize = 4;
pub const MAX_OWN_SCAN: usize = 256;
pub const GRAPH_PROBES: usize = 32_768;
pub const MAX_TILES: usize = 4_096;
pub const SLOW_TICKS: u64 = 1_800;

pub const CHANNELS: usize = 8;
pub const GROUND: usize = 0;
pub const AIR: usize = 1;
pub const SURFACE: usize = 2;
pub const CONTROL: usize = 3;
pub const UNRESOLVED: usize = 4;
pub const FRIENDLY: usize = 5;
pub const OWN_ASSET: usize = 6;
pub const HOSTILE_ASSET: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assessment {
    Ineligible,
    Unresolved,
    NoOutput,
    Slow,
    Effective,
}

impl Assessment {
    pub const fn index(self) -> usize {
        match self {
            Self::Ineligible => 0,
            Self::Unresolved => 1,
            Self::NoOutput => 2,
            Self::Slow => 3,
            Self::Effective => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FireEstimateFacts {
    pub uncertain: bool,
    pub finish_ticks: Option<u64>,
    pub shots_to_finish: u32,
    pub output90_milli: u64,
}

pub const fn assess(legal: bool, fire: FireEstimateFacts, hp: i32) -> Assessment {
    if !legal {
        Assessment::Ineligible
    } else if fire.uncertain || hp <= 0 {
        Assessment::Unresolved
    } else {
        match fire.finish_ticks {
            None => Assessment::NoOutput,
            Some(ticks) if ticks > SLOW_TICKS && fire.shots_to_finish != 1 => Assessment::Slow,
            Some(_) => Assessment::Effective,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AssessmentCounts(pub [usize; 5]);

impl AssessmentCounts {
    pub fn add(&mut self, assessment: Assessment) {
        let slot = &mut self.0[assessment.index()];
        *slot = slot.saturating_add(1);
    }

    pub fn total(self) -> usize {
        self.0.into_iter().fold(0usize, usize::saturating_add)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AttackPair {
    pub actor: ActorId,
    pub target: ActorId,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PairEligibility {
    pub actor_owned: bool,
    pub actor_owned_by_hand: bool,
    pub actor_observed: bool,
    pub target_is_intelligence_contact: bool,
    pub actor_type_known: bool,
    pub target_type_known: bool,
}

impl PairEligibility {
    pub const fn admitted(self) -> bool {
        self.actor_owned
            && !self.actor_owned_by_hand
            && self.actor_observed
            && self.target_is_intelligence_contact
            && self.actor_type_known
            && self.target_type_known
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnTarget {
    pub actor: ActorId,
    pub target: Option<ActorId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PairBatch {
    pub pairs: Vec<AttackPair>,
    pub visited_own: usize,
    pub next_own_cursor: usize,
}

/// Reserve half of the bounded sample for proposed attacks, then rotate over
/// current own actors and add standing targets without duplicating pairs.
pub fn select_pairs(
    proposals: &[AttackPair],
    own: &[OwnTarget],
    own_cursor: usize,
    forces_enabled: bool,
) -> PairBatch {
    let mut pairs = BTreeSet::new();
    for pair in proposals.iter().take(MAX_PAIRS / 2) {
        pairs.insert(*pair);
    }
    let mut visited = 0usize;
    if forces_enabled {
        for source in own.iter().skip(own_cursor).take(MAX_OWN_SCAN) {
            visited = visited.saturating_add(1);
            if let Some(target) = source.target {
                pairs.insert(AttackPair { actor: source.actor, target });
            }
            if pairs.len() >= MAX_PAIRS { break; }
        }
    }
    let next_own_cursor = if visited == 0 {
        0
    } else {
        own_cursor.saturating_add(visited)
    };
    PairBatch {
        pairs: pairs.into_iter().take(MAX_PAIRS).collect(),
        visited_own: visited,
        next_own_cursor,
    }
}

pub fn bounded_build_quotes(type_ids: &[u32]) -> Vec<u32> {
    type_ids.iter().copied().take(MAX_BUILD_QUOTES).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub extent: Cell,
    pub side: u32,
    pub width: usize,
    pub height: usize,
}

impl Layout {
    pub fn new(extent: Cell) -> Option<Self> {
        if extent.0 == 0 || extent.1 == 0 { return None; }
        let mut side = 8u32;
        loop {
            let width = u32::from(extent.0).div_ceil(side) as usize;
            let height = u32::from(extent.1).div_ceil(side) as usize;
            if width.saturating_mul(height) <= MAX_TILES {
                return Some(Self { extent, side, width, height });
            }
            side = side.checked_mul(2)?;
        }
    }

    pub fn tile(self, cell: Cell) -> Option<(usize, usize)> {
        if cell.0 >= self.extent.0 || cell.1 >= self.extent.1 { return None; }
        Some((
            (u32::from(cell.0) / self.side) as usize,
            (u32::from(cell.1) / self.side) as usize,
        ))
    }

    pub fn center(self, x: usize, y: usize) -> Cell {
        (
            (x as u32 * self.side + self.side / 2)
                .min(u32::from(self.extent.0) - 1) as u16,
            (y as u32 * self.side + self.side / 2)
                .min(u32::from(self.extent.1) - 1) as u16,
        )
    }

    pub const fn tile_count(self) -> usize { self.width * self.height }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKnowledge {
    Unknown,
    Explored,
    Visible,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub layout: Layout,
    pub tick: u64,
    cells: Vec<[u32; CHANNELS]>,
    knowledge: Vec<TileKnowledge>,
}

impl Field {
    pub fn at(&self, cell: Cell) -> Option<&[u32; CHANNELS]> {
        let (x, y) = self.layout.tile(cell)?;
        self.cells.get(y.saturating_mul(self.layout.width).saturating_add(x))
    }

    pub fn knowledge_at(&self, cell: Cell) -> Option<TileKnowledge> {
        let (x, y) = self.layout.tile(cell)?;
        self.knowledge.get(y.saturating_mul(self.layout.width).saturating_add(x)).copied()
    }

    pub fn covered_tiles(&self, channel: usize) -> usize {
        if channel >= CHANNELS { return 0; }
        self.cells.iter().filter(|channels| channels[channel] > 0).count()
    }

    pub fn sample_centers(
        &mut self,
        mut knowledge: impl FnMut(Cell) -> TileKnowledge,
    ) -> usize {
        let mut known = 0usize;
        for y in 0..self.layout.height {
            for x in 0..self.layout.width {
                let state = knowledge(self.layout.center(x, y));
                if state != TileKnowledge::Unknown { known = known.saturating_add(1); }
                self.knowledge[y * self.layout.width + x] = state;
            }
        }
        known
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Accumulator {
    layout: Layout,
    delta: Vec<[i64; CHANNELS]>,
}

impl Accumulator {
    fn new(layout: Layout) -> Self {
        Self {
            layout,
            delta: vec![[0; CHANNELS];
                (layout.width + 1).saturating_mul(layout.height + 1)],
        }
    }

    fn add(&mut self, cell: Cell, reach: i32, channel: usize) {
        if channel >= CHANNELS || reach < 0 || self.layout.tile(cell).is_none() { return; }
        let layout = self.layout;
        let radius = i64::from(reach);
        let axis = |value: u16, extent: u16| {
            let value = i64::from(value);
            let cap = i64::from(extent) - 1;
            (
                ((value - radius).max(0) / i64::from(layout.side)) as usize,
                ((value + radius).min(cap) / i64::from(layout.side)) as usize + 1,
            )
        };
        let (x0, x1) = axis(cell.0, layout.extent.0);
        let (y0, y1) = axis(cell.1, layout.extent.1);
        let stride = layout.width + 1;
        for (x, y, sign) in [(x0, y0, 1), (x1, y0, -1), (x0, y1, -1), (x1, y1, 1)] {
            let index = y * stride + x;
            self.delta[index][channel] = self.delta[index][channel].saturating_add(sign);
        }
    }

    fn finish(mut self, tick: u64) -> Field {
        let layout = self.layout;
        let stride = layout.width + 1;
        let mut cells = Vec::with_capacity(layout.tile_count());
        for y in 0..layout.height {
            let mut run = [0i64; CHANNELS];
            for x in 0..layout.width {
                let index = y * stride + x;
                let mut value = [0u32; CHANNELS];
                for channel in 0..CHANNELS {
                    run[channel] = run[channel].saturating_add(self.delta[index][channel]);
                    let above = if y == 0 {
                        0
                    } else {
                        self.delta[(y - 1) * stride + x][channel]
                    };
                    self.delta[index][channel] = run[channel].saturating_add(above);
                    value[channel] = self.delta[index][channel]
                        .clamp(0, i64::from(u32::MAX)) as u32;
                }
                cells.push(value);
            }
        }
        Field {
            layout,
            tick,
            cells,
            knowledge: vec![TileKnowledge::Unknown; layout.tile_count()],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnSource {
    pub cell: Cell,
    pub building: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponEffect {
    Disabled,
    Repair,
    MindControl,
    Direct,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProjectileFacts {
    pub anti_ground: bool,
    pub anti_air: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservedWeapon {
    pub range_cells: i32,
    pub effect: WeaponEffect,
    pub projectile: Option<ProjectileFacts>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ComplexWeaponModes {
    pub open_topped: bool,
    pub bunker: bool,
    pub deploy_fire: bool,
    pub spawns: bool,
}

impl ComplexWeaponModes {
    pub const fn any(self) -> bool {
        self.open_topped || self.bunker || self.deploy_fire || self.spawns
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostileSource<'a> {
    pub cell: Cell,
    pub type_known: bool,
    pub building: bool,
    pub operational: bool,
    pub gunner: bool,
    pub weapon_record_count: usize,
    pub occupied_reach: Option<i32>,
    pub complex_modes: ComplexWeaponModes,
    pub weapons: &'a [Option<ObservedWeapon>],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegionGraph {
    pub ground: Vec<(usize, usize)>,
    pub water: Vec<(usize, usize)>,
    pub probes: usize,
    pub budget_exhausted: bool,
}

impl RegionGraph {
    /// Accept only host-witnessed adjacent coarse edges and preserve the
    /// original graph probe ceiling. Missing edges remain unknown.
    pub fn from_witnesses(
        layout: Layout,
        ground: &[(usize, usize)],
        water: &[(usize, usize)],
        probes: usize,
        budget_exhausted: bool,
    ) -> Self {
        let tiles = layout.tile_count();
        let adjacent = |a: usize, b: usize| {
            if a >= tiles || b >= tiles { return false; }
            let (ax, ay) = (a % layout.width, a / layout.width);
            let (bx, by) = (b % layout.width, b / layout.width);
            ax.abs_diff(bx).saturating_add(ay.abs_diff(by)) == 1
        };
        let mut result = Self {
            ground: ground.iter().copied().filter(|(a, b)| adjacent(*a, *b)).collect(),
            water: water.iter().copied().filter(|(a, b)| adjacent(*a, *b)).collect(),
            probes: probes.min(GRAPH_PROBES),
            budget_exhausted: budget_exhausted || probes > GRAPH_PROBES,
        };
        result.ground.sort_unstable();
        result.ground.dedup();
        result.water.sort_unstable();
        result.water.dedup();
        result
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub field: Field,
    pub graph: RegionGraph,
    pub own: usize,
    pub hostile: usize,
    pub known_tiles: usize,
    pub truncated: bool,
}

/// Build a bounded potential-source field. The closure supplies visibility
/// state only for coarse tile centres; zero sources never proves safety.
pub fn build_field(
    tick: u64,
    extent: Cell,
    own_sources: &[OwnSource],
    hostile_sources: &[HostileSource<'_>],
    mut knowledge_at: impl FnMut(Cell) -> TileKnowledge,
) -> Option<Snapshot> {
    let layout = Layout::new(extent)?;
    let mut accumulator = Accumulator::new(layout);
    let mut truncated = own_sources.len() > MAX_SOURCES || hostile_sources.len() > MAX_SOURCES;
    let mut own = 0usize;
    for source in own_sources.iter().take(MAX_SOURCES) {
        own = own.saturating_add(1);
        accumulator.add(source.cell, 0, FRIENDLY);
        if source.building { accumulator.add(source.cell, 0, OWN_ASSET); }
    }

    let mut hostile = 0usize;
    for source in hostile_sources.iter().take(MAX_SOURCES) {
        hostile = hostile.saturating_add(1);
        if !source.type_known {
            accumulator.add(source.cell, 0, UNRESOLVED);
            continue;
        }
        if source.building { accumulator.add(source.cell, 0, HOSTILE_ASSET); }
        let mut reach = [-1i32; 5];
        if let Some(occupied) = source.occupied_reach {
            reach[UNRESOLVED] = occupied.max(0);
        }
        if !source.building || source.operational {
            let count = if source.gunner {
                1
            } else {
                source.weapon_record_count.max(if source.building { 2 } else { 0 })
            };
            if count > MAX_SLOTS {
                truncated = true;
                reach[UNRESOLVED] = reach[UNRESOLVED].max(0);
            }
            for slot in 0..count.min(MAX_SLOTS) {
                let Some(weapon) = source.weapons.get(slot).copied().flatten() else { continue; };
                let radius = weapon.range_cells.max(0);
                match weapon.effect {
                    WeaponEffect::Disabled | WeaponEffect::Repair => {}
                    WeaponEffect::MindControl => {
                        reach[CONTROL] = reach[CONTROL].max(radius.saturating_add(2));
                    }
                    WeaponEffect::Direct => match weapon.projectile {
                        Some(projectile) => {
                            if projectile.anti_ground {
                                reach[GROUND] = reach[GROUND].max(radius);
                                reach[SURFACE] = reach[SURFACE].max(radius);
                            }
                            if projectile.anti_air {
                                reach[AIR] = reach[AIR].max(radius);
                            }
                        }
                        None => reach[UNRESOLVED] = reach[UNRESOLVED].max(radius),
                    },
                    WeaponEffect::Other => {
                        reach[UNRESOLVED] = reach[UNRESOLVED].max(radius);
                    }
                }
            }
            if source.complex_modes.any() {
                reach[UNRESOLVED] = reach[UNRESOLVED].max(0);
            }
        }
        for (channel, radius) in reach.into_iter().enumerate() {
            accumulator.add(source.cell, radius, channel);
        }
    }

    let mut field = accumulator.finish(tick);
    let known_tiles = field.sample_centers(&mut knowledge_at);
    Some(Snapshot {
        field,
        graph: RegionGraph { budget_exhausted: true, ..RegionGraph::default() },
        own,
        hostile,
        known_tiles,
        truncated,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RuleIdentity {
    pub address: usize,
    pub source_hash: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SamplePlan {
    pub tick: u64,
    pub rules_changed: bool,
    pub rules_reused: bool,
    pub knowledge_required: bool,
    pub field_required: bool,
    pub own_cursor: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shadow {
    enabled: bool,
    knowledge_ready: bool,
    rule_identity: Option<RuleIdentity>,
    last_tick: Option<u64>,
    next_sample: u64,
    next_field: u64,
    field: Option<Snapshot>,
    own_cursor: usize,
}

impl Shadow {
    pub const fn new(enabled: bool) -> Self {
        Self {
            enabled,
            knowledge_ready: false,
            rule_identity: None,
            last_tick: None,
            next_sample: 0,
            next_field: 0,
            field: None,
            own_cursor: 0,
        }
    }

    pub const fn enabled(&self) -> bool { self.enabled }
    pub const fn knowledge_ready(&self) -> bool { self.knowledge_ready }
    pub const fn field(&self) -> Option<&Snapshot> { self.field.as_ref() }
    pub const fn own_cursor(&self) -> usize { self.own_cursor }

    pub fn begin_sample(&mut self, tick: u64, identity: RuleIdentity) -> Option<SamplePlan> {
        if !self.enabled { return None; }
        let previous = self.rule_identity;
        let rules_changed = previous != Some(identity);
        let clock_rewound = self.last_tick.is_some_and(|old| tick < old);
        if rules_changed || clock_rewound {
            self.knowledge_ready = false;
            self.field = None;
            self.next_sample = 0;
            self.next_field = 0;
            self.own_cursor = 0;
            self.rule_identity = Some(identity);
        }
        self.last_tick = Some(tick);
        if tick < self.next_sample { return None; }
        self.next_sample = tick.saturating_add(SAMPLE_TICKS);
        let field_required = tick >= self.next_field;
        if field_required { self.next_field = tick.saturating_add(FIELD_TICKS); }
        Some(SamplePlan {
            tick,
            rules_changed,
            rules_reused: rules_changed && previous.is_some(),
            knowledge_required: !self.knowledge_ready,
            field_required,
            own_cursor: self.own_cursor,
        })
    }

    pub fn commit_knowledge(&mut self) { self.knowledge_ready = true; }
    pub fn publish_field(&mut self, snapshot: Option<Snapshot>) { self.field = snapshot; }

    pub fn finish_pair_scan(&mut self, visited: usize) {
        self.own_cursor = if visited == 0 {
            0
        } else {
            self.own_cursor.saturating_add(visited)
        };
    }
}
