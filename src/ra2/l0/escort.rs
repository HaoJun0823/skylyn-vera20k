//! Follow-post geometry ported from legacy assist/escort.rs. No reservations or commands.
/// A bodyguard should follow the engineer, not the target building. Place the
/// rally post behind the engineer's direction of travel (two cells behind),
/// not on the occupied Capture destination. Adjacent alternatives cope with
/// a wall, another unit or a map edge without random tie-breaking.
pub fn follow_post(
    engineer: (u16, u16),
    target: (u16, u16),
    mut available: impl FnMut((u16, u16)) -> bool,
) -> Option<(u16, u16)> {
    let vx = (i32::from(target.0) - i32::from(engineer.0)).signum();
    let vy = (i32::from(target.1) - i32::from(engineer.1)).signum();
    if vx == 0 && vy == 0 {
        return None;
    }
    let centre = (
        i32::from(engineer.0) - 2 * vx,
        i32::from(engineer.1) - 2 * vy,
    );
    const NEAR: &[(i32, i32)] = &[
        (0, 0), (0, -1), (0, 1), (-1, 0), (1, 0),
        (-1, -1), (1, -1), (-1, 1), (1, 1),
    ];
    NEAR.iter().find_map(|(dx, dy)| {
        let cell = (
            u16::try_from(centre.0 + *dx).ok()?,
            u16::try_from(centre.1 + *dy).ok()?,
        );
        available(cell).then_some(cell)
    })
}

