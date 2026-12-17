//! Shared held/contested/enemy/safe terrain reading migrated from Legacy
//! `assist/terrain.rs`. Only currently visible enemy contacts participate.

use std::collections::BTreeSet;

pub type Cell = (u16, u16);

pub const HELD_RADIUS_CELLS: i32 = 6;
pub const SAFE_DISTANCE_CELLS: i32 = 14;

pub fn cell_distance(a: Cell, b: Cell) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ground {
    Held,
    Safe,
    Contested,
    Enemy,
}

impl Ground {
    pub const fn buildable(self) -> bool {
        matches!(self, Self::Held | Self::Safe)
    }

    pub const fn recoverable(self) -> bool {
        matches!(self, Self::Held | Self::Safe)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Front {
    pub home: Cell,
    pub their_base: Option<Cell>,
}

impl Front {
    pub fn length(self) -> Option<i32> {
        self.their_base.map(|base| cell_distance(self.home, base))
    }

    pub fn beyond_the_line(self, cell: Cell) -> bool {
        let Some(their_base) = self.their_base else { return false; };
        cell_distance(self.home, cell) > cell_distance(self.home, their_base) / 2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibleContact {
    pub cell: Cell,
    pub building: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Space {
    held: Vec<Cell>,
    enemy_ground: Vec<Cell>,
    contested: Vec<Cell>,
    front: Option<Front>,
}

impl Space {
    pub fn read(held: &[Cell], base: Option<Cell>, visible: &[VisibleContact]) -> Self {
        let contested: Vec<_> = visible.iter().map(|contact| contact.cell).collect();
        let enemy_ground: Vec<_> = visible.iter()
            .filter(|contact| contact.building)
            .map(|contact| contact.cell)
            .collect();
        let their_base = enemy_ground.iter().copied()
            .min_by_key(|cell| base.map_or(i32::MAX, |home| cell_distance(home, *cell)));
        Self {
            held: held.to_vec(),
            enemy_ground,
            contested,
            front: base.map(|home| Front { home, their_base }),
        }
    }

    /// Ordered worst-first: hostile building ground outranks visible mobile
    /// contest, which outranks the house's own apron.
    pub fn ground_at(&self, cell: Cell) -> Ground {
        if self.enemy_ground.iter().any(|enemy|
            cell_distance(*enemy, cell) <= SAFE_DISTANCE_CELLS)
        {
            return Ground::Enemy;
        }
        if self.contested.iter().any(|enemy|
            cell_distance(*enemy, cell) <= SAFE_DISTANCE_CELLS)
        {
            return Ground::Contested;
        }
        if self.held.iter().any(|held|
            cell_distance(*held, cell) <= HELD_RADIUS_CELLS)
        {
            return Ground::Held;
        }
        Ground::Safe
    }

    pub fn held_near(&self, cell: Cell, cells: i32) -> bool {
        self.held.iter().any(|held| cell_distance(*held, cell) <= cells)
    }

    pub const fn front(&self) -> Option<Front> { self.front }

    /// Generate bounded rings from home, retain buildable cells outside the
    /// existing apron, and rank nearest first with deterministic cell ties.
    pub fn expansion_cells(&self, reach: i32, step: i32, extent: Cell) -> Vec<Cell> {
        let Some(home) = self.front.map(|front| front.home) else { return Vec::new(); };
        let step = step.max(1);
        let mut seen = BTreeSet::new();
        let mut cells = Vec::new();
        let mut radius = HELD_RADIUS_CELLS;
        while radius <= reach {
            for dx in (-radius..=radius).step_by(step as usize) {
                for dy in (-radius..=radius).step_by(step as usize) {
                    if dx.abs() != radius && dy.abs() != radius { continue; }
                    let Some(x) = offset_cell(home.0, dx, extent.0) else { continue; };
                    let Some(y) = offset_cell(home.1, dy, extent.1) else { continue; };
                    let cell = (x, y);
                    if !seen.insert(cell) { continue; }
                    if self.ground_at(cell).buildable()
                        && !self.held_near(cell, HELD_RADIUS_CELLS)
                    {
                        cells.push(cell);
                    }
                }
            }
            let Some(next) = radius.checked_add(step) else { break; };
            radius = next;
        }
        cells.sort_by_key(|cell| (cell_distance(home, *cell), *cell));
        cells
    }
}

fn offset_cell(base: u16, delta: i32, extent: u16) -> Option<u16> {
    let value = i32::from(base).checked_add(delta)?;
    (0..i32::from(extent)).contains(&value)
        .then(|| u16::try_from(value).ok())
        .flatten()
}
