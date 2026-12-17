//! V36 bounded A* from legacy assist/navigation.rs, shared L0 read-only query.
//! Only use on a verified matching movement projection; lack of a route on
//! this grid is not proof of a native rule prohibition.
use std::{cmp::Reverse, collections::BinaryHeap};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RouteError { InvalidGrid, NoRouteInObservedGrid, SearchLimit }
const MAX_MAP_CELLS: usize = 256 * 256;
const MAX_EXPANSIONS: usize = 4_096;
const WAYPOINT_STEPS: usize = 9;

const NEIGHBORS: [(i32,i32,i32);8] = [
    (-1,0,10),(1,0,10),(0,-1,10),(0,1,10),
    (-1,-1,14),(1,-1,14),(-1,1,14),(1,1,14),
];

fn diagonal_cost(a:(u16,u16), b:(u16,u16)) -> i32 {
    let dx = i32::from(a.0.abs_diff(b.0));
    let dy = i32::from(a.1.abs_diff(b.1));
    dx.max(dy).saturating_mul(10).saturating_add(dx.min(dy).saturating_mul(4))
}

/// Pure shortest route, in actual grid cells, with diagonal corner-cutting
/// forbidden. A caller can provide any terrain passability; production uses
/// `Observation::is_ground_walkable` and `can_reach` on this same ground layer.
pub fn ground_route<F>(extent:(u16,u16), start:(u16,u16), end:(u16,u16),
    mut passable:F,
) -> Result<Vec<(u16,u16)>, RouteError>
where F:FnMut((u16,u16))->bool {
    let width = usize::from(extent.0);
    let height = usize::from(extent.1);
    let area = width.checked_mul(height).ok_or(RouteError::InvalidGrid)?;
    if width == 0 || height == 0 || area > MAX_MAP_CELLS
        || usize::from(start.0) >= width || usize::from(start.1) >= height
        || usize::from(end.0) >= width || usize::from(end.1) >= height
    { return Err(RouteError::InvalidGrid); }
    let index = |cell:(u16,u16)| usize::from(cell.1)*width + usize::from(cell.0);
    let from = index(start);
    let goal = index(end);
    if from == goal { return Ok(vec![start]); }
    if !passable(end) { return Err(RouteError::NoRouteInObservedGrid); }
    let mut score = vec![i32::MAX;area];
    let mut parent = vec![usize::MAX;area];
    let mut queue = BinaryHeap::new();
    score[from] = 0;
    queue.push((Reverse(diagonal_cost(start,end)),Reverse(0i32),Reverse(from)));
    let mut expanded = 0;
    while let Some((_,Reverse(cost),Reverse(current))) = queue.pop() {
        if cost != score[current] { continue; }
        if current == goal {
            let mut cells = Vec::new();
            let mut at = current;
            loop {
                cells.push(((at % width) as u16,(at / width) as u16));
                if at == from { break; }
                at = parent[at];
                if at == usize::MAX { return Err(RouteError::InvalidGrid); }
            }
            cells.reverse();
            return Ok(cells);
        }
        expanded += 1;
        if expanded >= MAX_EXPANSIONS { return Err(RouteError::SearchLimit); }
        let x = (current % width) as i32;
        let y = (current / width) as i32;
        for (dx,dy,move_cost) in NEIGHBORS {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                continue;
            }
            let next = (nx as u16,ny as u16);
            if !passable(next) { continue; }
            if dx != 0 && dy != 0 {
                // A diagonal between two obstructing building corners is not
                // a passable corridor, no matter what the diagonal cell says.
                if !passable(((x+dx) as u16,y as u16))
                    || !passable((x as u16,(y+dy) as u16))
                { continue; }
            }
            let n = index(next);
            let candidate = cost.saturating_add(move_cost);
            if candidate >= score[n] { continue; }
            score[n] = candidate;
            parent[n] = current;
            queue.push((Reverse(candidate.saturating_add(diagonal_cost(next,end))),
                Reverse(candidate),Reverse(n)));
        }
    }
    Err(RouteError::NoRouteInObservedGrid)
}

/// The last cell of a short native-followable portion of the path, **not**
/// the global destination itself. A single native walk to this post lets the
/// engine run its own locomotor rules; L3 retains the original objective. Long excursions are intentionally
/// broken at bends; a ten-cell waypoint is an escape from a cliff corner,
/// not a command to follow 100 private grid steps.
pub fn next_post(path:&[(u16,u16)]) -> Option<(u16,u16)> {
    if path.len() < 3 { return None; }
    let end = (path.len()-1).min(WAYPOINT_STEPS);
    // Prefer a post just past the first significant bend. With no bend, the
    // 9-cell intermediate goal is still shorter than the stuck long walk.
    let mut turn = None;
    for i in 2..=end {
        let dx0 = i32::from(path[i-1].0)-i32::from(path[i-2].0);
        let dy0 = i32::from(path[i-1].1)-i32::from(path[i-2].1);
        let dx1 = i32::from(path[i].0)-i32::from(path[i-1].0);
        let dy1 = i32::from(path[i].1)-i32::from(path[i-1].1);
        if dx0 != dx1 || dy0 != dy1 { turn = Some(i); break; }
    }
    Some(path[turn.map_or(end, |i| (i+2).min(end))])
}

