//! Ported from legacy/vera20k/src/sim/strategy/assist/ore.rs.
//! GPL-3.0-only; stock is reachable observed ore stages, not credits.
const DENSITY_PER_HARVESTER: u32 = 55;
/// Bays unload serially. Beyond three trucks per bay the cost of another one
/// usually buys more useful army instead. The density survey may request a
/// second bay if the map has enough reachable ore to keep it busy.
pub const HARVESTERS_PER_BAY: usize = 3;

/// The desired economic capacity for the ore the house can actually work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Targets {
    pub harvesters: usize,
    pub refineries: usize,
}

/// Produce an ore-bound target, allowing for longer collection trips without
/// assuming that a rich-looking map can support an infinite number of trucks.
/// `stock` is the sum of the native growth stages + 1 on reachable ore tiles.
/// It is not a currency value: mods can change the value of ore/gems.
pub fn targets(stock: u32, mean_distance: u32, refineries: usize) -> Targets {
    if stock == 0 {
        // The first refinery is an opening prerequisite, not an expansion.
        return Targets { harvesters: 0, refineries: 1 };
    }
    let basic = stock.saturating_add(DENSITY_PER_HARVESTER - 1) / DENSITY_PER_HARVESTER;
    let demand = if mean_distance > 24 {
        basic.saturating_add((basic + 1) / 2)
    } else if mean_distance > 12 {
        basic.saturating_add((basic + 2) / 3)
    } else {
        basic
    };
    let demand = usize::try_from(demand).unwrap_or(usize::MAX);
    let refineries_wanted=demand.div_ceil(HARVESTERS_PER_BAY).max(1);
    Targets {
        harvesters: demand.min(refineries.max(1).saturating_mul(HARVESTERS_PER_BAY)),
        refineries: refineries_wanted,
    }
}


use std::collections::BTreeMap;
fn cell_distance(a:(u16,u16),b:(u16,u16))->i32 {i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patch {
    pub cell: (u16, u16),
    pub stock: u32,
}

/// Derive patches from the honest ore memory in one O(n log n) pass. A patch's
/// representative is an actual seen ore cell, so native Harvest receives a
/// valid ore destination (not an arbitrary bucket centre).
pub fn ore_patches(known: &BTreeMap<(u16, u16), u8>) -> Vec<Patch> {
    let mut buckets: BTreeMap<(u16, u16), Patch> = BTreeMap::new();
    for (&cell, &stage) in known {
        let bucket = (cell.0 / 8, cell.1 / 8);
        let entry = buckets.entry(bucket).or_insert(Patch { cell, stock: 0 });
        entry.stock = entry.stock.saturating_add(u32::from(stage) + 1);
        // Keep a stable, real ore cell close to the centre of the bucket.
        let centre = (u32::from(bucket.0) * 8 + 4, u32::from(bucket.1) * 8 + 4);
        let distance = |at: (u16, u16)| {
            u32::from(at.0).abs_diff(centre.0) + u32::from(at.1).abs_diff(centre.1)
        };
        if distance(cell) < distance(entry.cell) {
            entry.cell = cell;
        }
    }
    buckets.into_values().collect()
}

/// Rank the economy of an expedition instead of choosing the nearest single
/// mineral tile. Remoteness is a cost, richness a benefit; actual reachability
/// and current observed threats are hard gates supplied by the caller.
/// The score is a policy heuristic, never an invented native ore value.
pub fn best_patch(
    from: (u16, u16), patches: &[Patch],
    max_trip: i32,
    mut available: impl FnMut((u16, u16)) -> bool,
) -> Option<(u16, u16)> {
    patches.iter().copied()
        .filter(|patch| cell_distance(from, patch.cell) <= max_trip
            && available(patch.cell))
        .max_by_key(|patch| {
            let distance = cell_distance(from, patch.cell);
            (i64::from(patch.stock.min(512)) * 12 - i64::from(distance) * 2,
                std::cmp::Reverse(distance), std::cmp::Reverse(patch.cell))
        })
        .map(|patch| patch.cell)
}

