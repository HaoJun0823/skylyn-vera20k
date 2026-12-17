//! Host-side diagnostics migrated from Legacy `assist/perf.rs`. Profiling
//! receives host monotonic time and counters; none of its values enter policy,
//! replay state, command admission, or simulation cadence.

pub const PHASE_COUNT: usize = 7;
pub const PHASES: [&str; PHASE_COUNT] = [
    "observation",
    "strategy",
    "production",
    "specialists",
    "tactical",
    "fronts",
    "final_review",
];
pub const PERIOD: u64 = 600;
pub const LATENCY_US: [u128; 10] = [
    100, 250, 500, 1_000, 2_000, 4_000, 8_000, 16_000, 32_000, 64_000,
];
pub const LATENCY_BUCKETS: usize = LATENCY_US.len() + 1;
pub const MEMO_COUNT: usize = 10;
pub const MEMO_NAMES: [&str; MEMO_COUNT] = [
    "native_fire",
    "can_hurt",
    "fire_estimate",
    "weapon_ranges",
    "weapon_match",
    "can_build",
    "producer",
    "cost",
    "operational",
    "naval_site",
];

pub fn latency_bucket(nanos: u128) -> usize {
    LATENCY_US.iter()
        .position(|micros| nanos <= micros.saturating_mul(1_000))
        .unwrap_or(LATENCY_US.len())
}

/// `None` means the percentile lies above the last finite bucket.
pub fn p95_upper(histogram: &[u64; LATENCY_BUCKETS], samples: u64) -> Option<u128> {
    if samples == 0 { return None; }
    let rank = samples.saturating_mul(95).div_ceil(100);
    let mut seen = 0u64;
    for (index, count) in histogram.iter().enumerate() {
        seen = seen.saturating_add(*count);
        if seen >= rank { return LATENCY_US.get(index).copied(); }
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
    last_nanos: Option<u128>,
    nanos: [u128; PHASE_COUNT],
}

impl Clock {
    /// The callback is never invoked while profiling is disabled.
    pub fn start(enabled: bool, now: impl FnOnce() -> u128) -> Self {
        Self {
            last_nanos: if enabled { Some(now()) } else { None },
            nanos: [0; PHASE_COUNT],
        }
    }

    /// Close one phase and start the next using a host monotonic timestamp.
    /// Invalid phase indices do not read the host clock.
    pub fn stamp(&mut self, phase: usize, now: impl FnOnce() -> u128) {
        if phase >= PHASE_COUNT { return; }
        if let Some(last) = self.last_nanos {
            let current = now();
            self.nanos[phase] = self.nanos[phase]
                .saturating_add(current.saturating_sub(last));
            self.last_nanos = Some(current);
        }
    }

    pub fn finish(mut self, now: impl FnOnce() -> u128)
        -> Option<[u128; PHASE_COUNT]>
    {
        self.last_nanos?;
        self.stamp(PHASE_COUNT - 1, now);
        Some(self.nanos)
    }
}

pub trait SaturatingMerge {
    fn merge(&mut self, other: Self);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoStats {
    pub hits: u64,
    pub misses: u64,
    pub bypass: u64,
}

impl SaturatingMerge for MemoStats {
    fn merge(&mut self, other: Self) {
        self.hits = self.hits.saturating_add(other.hits);
        self.misses = self.misses.saturating_add(other.misses);
        self.bypass = self.bypass.saturating_add(other.bypass);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShotProjectionStats {
    pub full_queries: u64,
    pub target_queries: u64,
    pub projection_passes: u64,
    pub projected_rows: u64,
    pub index_builds: u64,
    pub indexed_rows: u64,
}

impl SaturatingMerge for ShotProjectionStats {
    fn merge(&mut self, other: Self) {
        self.full_queries = self.full_queries.saturating_add(other.full_queries);
        self.target_queries = self.target_queries.saturating_add(other.target_queries);
        self.projection_passes = self.projection_passes.saturating_add(other.projection_passes);
        self.projected_rows = self.projected_rows.saturating_add(other.projected_rows);
        self.index_builds = self.index_builds.saturating_add(other.index_builds);
        self.indexed_rows = self.indexed_rows.saturating_add(other.indexed_rows);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PerimeterStats {
    pub queries: u64,
    pub hits: u64,
    pub scans: u64,
    pub bypasses: u64,
    pub offsets: u64,
    pub emitted_rows: u64,
    pub stores: u64,
    pub stored_rows: u64,
}

impl SaturatingMerge for PerimeterStats {
    fn merge(&mut self, other: Self) {
        self.queries = self.queries.saturating_add(other.queries);
        self.hits = self.hits.saturating_add(other.hits);
        self.scans = self.scans.saturating_add(other.scans);
        self.bypasses = self.bypasses.saturating_add(other.bypasses);
        self.offsets = self.offsets.saturating_add(other.offsets);
        self.emitted_rows = self.emitted_rows.saturating_add(other.emitted_rows);
        self.stores = self.stores.saturating_add(other.stores);
        self.stored_rows = self.stored_rows.saturating_add(other.stored_rows);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpatialRangeStats {
    pub queries: u64,
    pub column_queries: u64,
    pub range_seeks: u64,
    pub bucket_entries: u64,
    pub selected_buckets: u64,
    pub candidate_rows: u64,
}

impl SaturatingMerge for SpatialRangeStats {
    fn merge(&mut self, other: Self) {
        self.queries = self.queries.saturating_add(other.queries);
        self.column_queries = self.column_queries.saturating_add(other.column_queries);
        self.range_seeks = self.range_seeks.saturating_add(other.range_seeks);
        self.bucket_entries = self.bucket_entries.saturating_add(other.bucket_entries);
        self.selected_buckets = self.selected_buckets.saturating_add(other.selected_buckets);
        self.candidate_rows = self.candidate_rows.saturating_add(other.candidate_rows);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RouteMemoStats {
    pub searches: u64,
    pub queries: u64,
    pub evaluations: u64,
    pub hits: u64,
    pub allocations: u64,
    pub allocated_cells: u64,
}

impl SaturatingMerge for RouteMemoStats {
    fn merge(&mut self, other: Self) {
        self.searches = self.searches.saturating_add(other.searches);
        self.queries = self.queries.saturating_add(other.queries);
        self.evaluations = self.evaluations.saturating_add(other.evaluations);
        self.hits = self.hits.saturating_add(other.hits);
        self.allocations = self.allocations.saturating_add(other.allocations);
        self.allocated_cells = self.allocated_cells.saturating_add(other.allocated_cells);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FeatureFlags {
    pub shot_cache: bool,
    pub perimeter_cache: bool,
    pub spatial_range: bool,
    pub route_memo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeterInput {
    pub tick: u64,
    pub nanos: [u128; PHASE_COUNT],
    pub own: usize,
    pub known: usize,
    pub memo: [MemoStats; MEMO_COUNT],
    pub shots: ShotProjectionStats,
    pub perimeter: PerimeterStats,
    pub spatial: SpatialRangeStats,
    pub route: RouteMemoStats,
    pub orders: usize,
    pub intents: usize,
    pub features: FeatureFlags,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileSnapshot {
    pub tick: u64,
    pub samples: u64,
    pub own: usize,
    pub known: usize,
    pub mean_us: u128,
    pub peak_us: u128,
    pub orders: u64,
    pub intents: u64,
    pub phase_mean_us: [u128; PHASE_COUNT],
    pub p95_upper_us: Option<u128>,
    pub latency: [u64; LATENCY_BUCKETS],
    pub memo: [MemoStats; MEMO_COUNT],
    pub shots: ShotProjectionStats,
    pub perimeter: PerimeterStats,
    pub spatial: SpatialRangeStats,
    pub route: RouteMemoStats,
    pub features: FeatureFlags,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meter {
    samples: u64,
    total: [u128; PHASE_COUNT],
    peak: u128,
    latency: [u64; LATENCY_BUCKETS],
    memo: [MemoStats; MEMO_COUNT],
    shots: ShotProjectionStats,
    perimeter: PerimeterStats,
    spatial: SpatialRangeStats,
    route: RouteMemoStats,
    orders: u64,
    intents: u64,
}

impl Meter {
    pub const fn samples(&self) -> u64 { self.samples }

    /// Aggregate one completed host frame and publish/reset every 600 samples.
    pub fn record(&mut self, input: MeterInput) -> Option<ProfileSnapshot> {
        self.samples = self.samples.saturating_add(1);
        let frame = input.nanos.into_iter().fold(0u128, u128::saturating_add);
        self.peak = self.peak.max(frame);
        let bucket = latency_bucket(frame);
        self.latency[bucket] = self.latency[bucket].saturating_add(1);
        for (sum, value) in self.total.iter_mut().zip(input.nanos) {
            *sum = sum.saturating_add(value);
        }
        for (sum, value) in self.memo.iter_mut().zip(input.memo) { sum.merge(value); }
        self.shots.merge(input.shots);
        self.perimeter.merge(input.perimeter);
        self.spatial.merge(input.spatial);
        self.route.merge(input.route);
        self.orders = self.orders.saturating_add(input.orders as u64);
        self.intents = self.intents.saturating_add(input.intents as u64);
        if self.samples < PERIOD { return None; }

        let divisor = u128::from(self.samples);
        let total = self.total.into_iter().fold(0u128, u128::saturating_add);
        let phase_mean_us = self.total.map(|value| value / divisor / 1_000);
        let snapshot = ProfileSnapshot {
            tick: input.tick,
            samples: self.samples,
            own: input.own,
            known: input.known,
            mean_us: total / divisor / 1_000,
            peak_us: self.peak / 1_000,
            orders: self.orders,
            intents: self.intents,
            phase_mean_us,
            p95_upper_us: p95_upper(&self.latency, self.samples),
            latency: self.latency,
            memo: self.memo,
            shots: self.shots,
            perimeter: self.perimeter,
            spatial: self.spatial,
            route: self.route,
            features: input.features,
        };
        *self = Self::default();
        Some(snapshot)
    }
}
