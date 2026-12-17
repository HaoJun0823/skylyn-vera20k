//! Original AutoPlay mining-field ranking, using observed route candidates.
fn cell_distance(a:(u16,u16),b:(u16,u16))->i32 {i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))}
pub fn ore_rank(from:(u16,u16),field:(u16,u16),haul:i32,workers:usize)
    ->(bool,i32,(u16,u16)) {
    (haul>24,haul.saturating_mul(2).saturating_add(cell_distance(from,field))
        .saturating_add((workers.min(8) as i32)*6),field)
}

