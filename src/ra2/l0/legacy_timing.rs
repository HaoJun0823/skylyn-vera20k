//! Original crate trip allowance from assist/tasks.rs. Retained as a
//! game-domain policy, NOT a general movement timeout or universal constant.
pub const CRATE_MAX_TRIP_FRAMES: u64 = 1800;

/// Same duration for the collector claim and task ledger.
pub fn crate_trip_frames(from: (u16, u16), to: (u16, u16)) -> u64 {
    let d = from.0.abs_diff(to.0).max(from.1.abs_diff(to.1));
    600u64
        .saturating_add(u64::from(d).saturating_mul(12))
        .min(CRATE_MAX_TRIP_FRAMES)
}
